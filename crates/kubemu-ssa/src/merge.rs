//! `structured-merge-diff/merge`: the `Updater` that applies
//! configurations and records updates, with conflicts.
//!
//! Every served kind has one version, so upstream's version converter is
//! the identity for the object's own version, and a manager recorded at
//! any other version counts as a missing version (dropped, as upstream
//! drops managers of versions the server no longer serves).

use std::fmt;

use serde_json::Value;

use crate::fieldpath::{ManagedFields, Path, Set, VersionedSet, path_string};
use crate::schema::Type;
use crate::typed::{self, Comparison, Errors};
use crate::value;

/// One field another manager owns with a different value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    pub manager: String,
    pub path: Path,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflicts(pub Vec<Conflict>);

impl Conflicts {
    pub fn to_set(&self) -> Set {
        Set::from_paths(self.0.iter().map(|c| c.path.as_slice()))
    }
}

/// Why an update or apply failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Conflicts(Conflicts),
    /// A value didn't fit its schema; the message is upstream's.
    Invalid(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(m) => f.write_str(m),
            Self::Conflicts(c) => {
                let s: Vec<String> =
                    c.0.iter()
                        .map(|c| {
                            format!(
                                "conflict with {}: {}",
                                value::go_quote(&c.manager),
                                path_string(&c.path)
                            )
                        })
                        .collect();
                f.write_str(&s.join("\n"))
            }
        }
    }
}

fn invalid(prefix: &str, e: Errors) -> Error {
    Error::Invalid(format!("{prefix}{e}"))
}

/// `merge.Updater` for one object version.
#[derive(Debug)]
pub struct Updater<'a, T: Type> {
    pub ty: &'a T,
    /// The version objects are at (`apps/v1`).
    pub version: &'a str,
    /// Reset fields for this version: excluded from every set.
    pub ignore: Option<&'a Set>,
}

impl<T: Type> Updater<'_, T> {
    fn filter(&self, s: Set) -> Set {
        match self.ignore {
            Some(i) => s.recursive_difference(i),
            None => s,
        }
    }

    /// `reconcileManagedFieldsWithSchemaChanges`.
    fn reconcile(&self, managers: ManagedFields) -> ManagedFields {
        managers
            .into_iter()
            .filter(|(_, vs)| vs.api_version == self.version)
            .map(
                |(m, vs)| match typed::reconcile_field_set(&vs.set, self.ty) {
                    Some(set) => (m, VersionedSet { set, ..vs }),
                    None => (m, vs),
                },
            )
            .collect()
    }

    fn update_inner(
        &self,
        old: &Value,
        new: &Value,
        mut managers: ManagedFields,
        workflow: &str,
        force: bool,
    ) -> Result<(ManagedFields, Comparison), Error> {
        let mut cmp = typed::compare(old, new, self.ty)
            .map_err(|e| invalid("failed to compare objects: ", e))?;
        if let Some(i) = self.ignore {
            cmp.exclude(i);
        }
        let changed = cmp.modified.union(&cmp.added);
        let mut conflicts: Vec<(String, Set)> = Vec::new();
        let mut removed: Vec<String> = Vec::new();
        let mut gone: Vec<String> = Vec::new();
        for (m, vs) in &managers {
            if m == workflow {
                continue;
            }
            if vs.api_version != self.version {
                gone.push(m.clone());
                continue;
            }
            let c = vs.set.intersection(&changed);
            if !c.empty() {
                conflicts.push((m.clone(), c));
            }
            if !cmp.removed.empty() {
                removed.push(m.clone());
            }
        }
        for m in gone {
            managers.remove(&m);
        }
        if !force && !conflicts.is_empty() {
            let mut out = Vec::new();
            for (m, s) in &conflicts {
                for p in s.paths() {
                    out.push(Conflict {
                        manager: m.clone(),
                        path: p,
                    });
                }
            }
            return Err(Error::Conflicts(Conflicts(out)));
        }
        for (m, c) in conflicts {
            if let Some(vs) = managers.get_mut(&m) {
                vs.set = vs.set.difference(&c);
            }
        }
        for m in removed {
            if let Some(vs) = managers.get_mut(&m) {
                vs.set = vs.set.difference(&cmp.removed);
            }
        }
        managers.retain(|_, vs| !vs.set.empty());
        Ok((managers, cmp))
    }

    /// `Updater.Update`: `manager` takes ownership of what changed.
    pub fn update(
        &self,
        live: &Value,
        new: &Value,
        managers: ManagedFields,
        manager: &str,
    ) -> Result<ManagedFields, Error> {
        let managers = self.reconcile(managers);
        let (mut managers, cmp) = self.update_inner(live, new, managers, manager, true)?;
        let prev = managers
            .get(manager)
            .map(|vs| vs.set.clone())
            .unwrap_or_default();
        let set = prev
            .difference(&cmp.removed)
            .union(&cmp.modified)
            .union(&cmp.added);
        let set = self.filter(set);
        if set.empty() {
            managers.remove(manager);
        } else {
            managers.insert(
                manager.to_owned(),
                VersionedSet {
                    set,
                    api_version: self.version.to_owned(),
                    applied: false,
                },
            );
        }
        Ok(managers)
    }

    /// `Updater.Apply`: the merged object, or `None` when it equals
    /// `live`, and the new managers.
    pub fn apply(
        &self,
        live: &Value,
        config: &Value,
        managers: ManagedFields,
        manager: &str,
        force: bool,
    ) -> Result<(Option<Value>, ManagedFields), Error> {
        let mut managers = self.reconcile(managers);
        let merged = typed::merge(live, config, self.ty)
            .map_err(|e| invalid("failed to merge config: ", e))?;
        let last = managers.get(manager).cloned();
        let set = typed::to_field_set(config, self.ty)
            .map_err(|e| invalid("failed to get field set: ", e))?;
        let set = self.filter(set);
        managers.insert(
            manager.to_owned(),
            VersionedSet {
                set,
                api_version: self.version.to_owned(),
                applied: true,
            },
        );
        let new = self.prune(merged, &managers, last.as_ref());
        let (managers, _) = self.update_inner(live, &new, managers, manager, force)?;
        let out = (!value::equals(live, &new)).then_some(new);
        Ok((out, managers))
    }

    fn prune(&self, merged: Value, managers: &ManagedFields, last: Option<&VersionedSet>) -> Value {
        let Some(last) = last.filter(|l| !l.set.empty()) else {
            return merged;
        };
        if last.api_version != self.version {
            return merged;
        }
        let ty = Some(self.ty);
        let pruned = typed::remove_items(
            &merged,
            &last.set.ensure_named_fields_are_members(ty),
            self.ty,
        );
        // addBackOwnedItems: everything any manager owns at this version.
        let mut owned = Set::new();
        for vs in managers
            .values()
            .filter(|vs| vs.api_version == self.version)
        {
            owned = owned.union(&vs.set);
        }
        let pruned = match (
            typed::to_field_set(&merged, self.ty),
            typed::to_field_set(&pruned, self.ty),
        ) {
            (Ok(ms), Ok(ps)) => {
                let ms = ms.ensure_named_fields_are_members(ty);
                let keep = ps
                    .ensure_named_fields_are_members(ty)
                    .union(&owned.ensure_named_fields_are_members(ty));
                typed::remove_items(&merged, &ms.difference(&keep), self.ty)
            }
            _ => pruned,
        };
        // addBackDanglingItems: fields the last apply set that were then
        // removed from the object stay removed only where it owned them.
        match (
            typed::to_field_set(&pruned, self.ty),
            typed::to_field_set(&merged, self.ty),
        ) {
            (Ok(ps), Ok(ms)) => {
                let ps = ps.ensure_named_fields_are_members(ty);
                let ms = ms.ensure_named_fields_are_members(ty);
                let l = last.set.ensure_named_fields_are_members(ty);
                typed::remove_items(&merged, &ms.difference(&ps).intersection(&l), self.ty)
            }
            _ => pruned,
        }
    }
}
