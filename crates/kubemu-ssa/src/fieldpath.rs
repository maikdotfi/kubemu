//! `structured-merge-diff/fieldpath`: path elements, paths, sets of paths
//! and their `fieldsV1` encoding.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde_json::{Map, Value};

use crate::schema::Type;
use crate::value;

/// One step into a value: a struct field or map key, a list item by its
/// associative keys, a set item by value, or a list item by index.
#[derive(Clone, Debug)]
pub enum PathElement {
    Field(String),
    /// Key fields, sorted by name.
    Key(Vec<(String, Value)>),
    Value(Value),
    Index(i64),
}

impl PathElement {
    fn rank(&self) -> u8 {
        match self {
            Self::Field(_) => 0,
            Self::Key(_) => 1,
            Self::Value(_) => 2,
            Self::Index(_) => 3,
        }
    }

    pub fn field(name: &str) -> Self {
        Self::Field(name.to_owned())
    }

    pub fn as_field(&self) -> Option<&str> {
        match self {
            Self::Field(f) => Some(f),
            _ => None,
        }
    }

    /// The `fieldsV1` key: `f:name`, `k:{...}`, `v:...` or `i:0`.
    pub fn serialize(&self) -> String {
        match self {
            Self::Field(f) => format!("f:{f}"),
            Self::Key(kv) => {
                let fields: Vec<String> = kv
                    .iter()
                    .map(|(k, v)| format!("{}:{}", value::go_quote(k), json_text(v)))
                    .collect();
                format!("k:{{{}}}", fields.join(","))
            }
            Self::Value(v) => format!("v:{}", json_text(v)),
            Self::Index(i) => format!("i:{i}"),
        }
    }

    /// Parses a `fieldsV1` key. `Ok(None)` is a key of an unknown type,
    /// which upstream skips.
    pub fn deserialize(s: &str) -> Result<Option<Self>, String> {
        let b = s.as_bytes();
        if b.len() < 2 {
            return Err("key must be 2 characters long:".into());
        }
        if b[1] != b':' {
            return Err(format!("missing colon: {s}"));
        }
        let rest = &s[2..];
        Ok(Some(match b[0] {
            b'f' => Self::Field(rest.to_owned()),
            b'v' => Self::Value(serde_json::from_str(rest).map_err(|e| e.to_string())?),
            b'k' => {
                let m: Map<String, Value> =
                    serde_json::from_str(rest).map_err(|e| e.to_string())?;
                Self::Key(m.into_iter().collect())
            }
            b'i' => Self::Index(rest.parse().map_err(|e| format!("{e}"))?),
            _ => return Ok(None),
        }))
    }
}

fn json_text(v: &Value) -> String {
    serde_json::to_string(v).unwrap_or_default()
}

impl Ord for PathElement {
    fn cmp(&self, rhs: &Self) -> Ordering {
        match (self, rhs) {
            (Self::Field(a), Self::Field(b)) => a.cmp(b),
            (Self::Key(a), Self::Key(b)) => {
                for ((an, av), (bn, bv)) in a.iter().zip(b) {
                    let c = an.cmp(bn).then_with(|| value::compare(av, bv));
                    if c != Ordering::Equal {
                        return c;
                    }
                }
                a.len().cmp(&b.len())
            }
            (Self::Value(a), Self::Value(b)) => value::compare(a, b),
            (Self::Index(a), Self::Index(b)) => a.cmp(b),
            _ => self.rank().cmp(&rhs.rank()),
        }
    }
}

impl PartialOrd for PathElement {
    fn partial_cmp(&self, rhs: &Self) -> Option<Ordering> {
        Some(self.cmp(rhs))
    }
}

impl PartialEq for PathElement {
    fn eq(&self, rhs: &Self) -> bool {
        self.cmp(rhs) == Ordering::Equal
    }
}

impl Eq for PathElement {}

impl fmt::Display for PathElement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Field(n) => write!(f, ".{n}"),
            Self::Key(kv) => {
                let s: Vec<String> = kv
                    .iter()
                    .map(|(k, v)| format!("{k}={}", value::to_string(v)))
                    .collect();
                write!(f, "[{}]", s.join(","))
            }
            Self::Value(v) => write!(f, "[={}]", value::to_string(v)),
            Self::Index(i) => write!(f, "[{i}]"),
        }
    }
}

/// A path from the root of an object.
pub type Path = Vec<PathElement>;

/// `.spec.containers[name="a"].image`.
pub fn path_string(p: &[PathElement]) -> String {
    p.iter().map(ToString::to_string).collect()
}

/// A set of paths, as a tree: `members` end here, `children` go deeper.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Set {
    pub members: BTreeSet<PathElement>,
    pub children: BTreeMap<PathElement, Set>,
}

impl Set {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_paths<'a>(paths: impl IntoIterator<Item = &'a [PathElement]>) -> Self {
        let mut s = Self::new();
        for p in paths {
            s.insert(p);
        }
        s
    }

    pub fn insert(&mut self, p: &[PathElement]) {
        let Some((last, init)) = p.split_last() else {
            return;
        };
        let mut s = self;
        for pe in init {
            s = s.children.entry(pe.clone()).or_default();
        }
        s.members.insert(last.clone());
    }

    pub fn has(&self, p: &[PathElement]) -> bool {
        let Some((last, init)) = p.split_last() else {
            return false;
        };
        let mut s = self;
        for pe in init {
            match s.children.get(pe) {
                Some(c) => s = c,
                None => return false,
            }
        }
        s.members.contains(last)
    }

    pub fn empty(&self) -> bool {
        self.members.is_empty() && self.children.values().all(Set::empty)
    }

    pub fn size(&self) -> usize {
        self.members.len() + self.children.values().map(Set::size).sum::<usize>()
    }

    pub fn union(&self, s2: &Set) -> Set {
        let mut out = self.clone();
        out.members.extend(s2.members.iter().cloned());
        for (pe, c) in &s2.children {
            match out.children.get_mut(pe) {
                Some(mine) => *mine = mine.union(c),
                None => {
                    out.children.insert(pe.clone(), c.clone());
                }
            }
        }
        out
    }

    pub fn intersection(&self, s2: &Set) -> Set {
        let members = self.members.intersection(&s2.members).cloned().collect();
        let mut children = BTreeMap::new();
        for (pe, c) in &self.children {
            if let Some(c2) = s2.children.get(pe) {
                let r = c.intersection(c2);
                if !r.empty() {
                    children.insert(pe.clone(), r);
                }
            }
        }
        Set { members, children }
    }

    pub fn difference(&self, s2: &Set) -> Set {
        let members = self.members.difference(&s2.members).cloned().collect();
        let mut children = BTreeMap::new();
        for (pe, c) in &self.children {
            match s2.children.get(pe) {
                Some(c2) => {
                    let d = c.difference(c2);
                    if !d.empty() {
                        children.insert(pe.clone(), d);
                    }
                }
                None => {
                    children.insert(pe.clone(), c.clone());
                }
            }
        }
        Set { members, children }
    }

    /// Like [`Set::difference`], but a member of `s2` also removes
    /// everything below it.
    pub fn recursive_difference(&self, s2: &Set) -> Set {
        let members = self.members.difference(&s2.members).cloned().collect();
        let mut children = BTreeMap::new();
        for (pe, c) in &self.children {
            if s2.members.contains(pe) {
                continue;
            }
            match s2.children.get(pe) {
                Some(c2) => {
                    let d = c.recursive_difference(c2);
                    if !d.empty() {
                        children.insert(pe.clone(), d);
                    }
                }
                None => {
                    children.insert(pe.clone(), c.clone());
                }
            }
        }
        Set { members, children }
    }

    pub fn with_prefix(&self, pe: &PathElement) -> Option<&Set> {
        self.children.get(pe)
    }

    /// Every path, members before children, each in order.
    pub fn paths(&self) -> Vec<Path> {
        let mut out = Vec::new();
        self.iterate(&mut Vec::new(), &mut out);
        out
    }

    fn iterate(&self, prefix: &mut Path, out: &mut Vec<Path>) {
        for m in &self.members {
            let mut p = prefix.clone();
            p.push(m.clone());
            out.push(p);
        }
        for (pe, c) in &self.children {
            prefix.push(pe.clone());
            c.iterate(prefix, out);
            prefix.pop();
        }
    }

    /// `EnsureNamedFieldsAreMembers`: a child that is a field the schema
    /// declares also becomes a member.
    pub fn ensure_named_fields_are_members<T: Type>(&self, ty: Option<&T>) -> Set {
        let atom = ty.map(Type::atom);
        let map = atom.as_ref().and_then(|a| a.map.as_ref());
        let mut members = self.members.clone();
        let mut children = BTreeMap::new();
        for (pe, c) in &self.children {
            let mut child_ty = None;
            match pe {
                PathElement::Field(name) => {
                    if let (Some(m), Some(t)) = (map, ty) {
                        child_ty = m.elem.clone();
                        if let Some(f) = t.field(name) {
                            members.insert(pe.clone());
                            child_ty = Some(f);
                        }
                    }
                }
                PathElement::Key(_) => {
                    if let Some(l) = atom.as_ref().and_then(|a| a.list.as_ref()) {
                        child_ty = Some(l.elem.clone());
                    }
                }
                _ => {}
            }
            children.insert(
                pe.clone(),
                c.ensure_named_fields_are_members(child_ty.as_ref()),
            );
        }
        Set { members, children }
    }

    /// The `fieldsV1` JSON of this set.
    pub fn to_fields_v1(&self) -> Value {
        Value::Object(self.emit(false))
    }

    fn emit(&self, include_self: bool) -> Map<String, Value> {
        let mut m = Map::new();
        if include_self && !(self.members.is_empty() && self.children.is_empty()) {
            m.insert(".".into(), Value::Object(Map::new()));
        }
        for pe in &self.members {
            if !self.children.contains_key(pe) {
                m.insert(pe.serialize(), Value::Object(Map::new()));
            }
        }
        for (pe, c) in &self.children {
            m.insert(
                pe.serialize(),
                Value::Object(c.emit(self.members.contains(pe))),
            );
        }
        m
    }

    /// Parses `fieldsV1`.
    pub fn from_fields_v1(v: &Value) -> Result<Set, String> {
        let Value::Object(m) = v else {
            return Err(format!("expected an object, got {v}"));
        };
        let (s, _) = read_v1(m)?;
        Ok(s.unwrap_or_default())
    }
}

fn read_v1(m: &Map<String, Value>) -> Result<(Option<Set>, bool), String> {
    let mut children: Option<Set> = None;
    let mut is_member = false;
    for (k, v) in m {
        if k == "." {
            is_member = true;
            continue;
        }
        let Some(pe) = PathElement::deserialize(k)? else {
            continue;
        };
        let (grand, child_member) = match v {
            Value::Object(cm) => read_v1(cm)?,
            _ => (None, true),
        };
        if child_member {
            children
                .get_or_insert_with(Set::new)
                .members
                .insert(pe.clone());
        }
        if let Some(g) = grand {
            let c = children.get_or_insert_with(Set::new);
            c.children.insert(pe, g);
        }
    }
    if children.is_none() {
        is_member = true;
    }
    Ok((children, is_member))
}

/// The fields a manager owns, the API version it owns them at, and
/// whether it got them by apply.
#[derive(Clone, Debug, PartialEq)]
pub struct VersionedSet {
    pub set: Set,
    pub api_version: String,
    pub applied: bool,
}

/// Managers by their identifier.
pub type ManagedFields = BTreeMap<String, VersionedSet>;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn f(n: &str) -> PathElement {
        PathElement::field(n)
    }

    #[test]
    fn fields_v1_round_trip() {
        let v = json!({
            "f:metadata": {"f:labels": {".": {}, "f:app": {}}},
            "f:spec": {"f:containers": {"k:{\"name\":\"a\"}": {".": {}, "f:image": {}, "f:name": {}}}},
            "f:x": {"v:\"b\"": {}, "i:3": {}},
        });
        let s = Set::from_fields_v1(&v).unwrap();
        assert!(s.has(&[f("metadata"), f("labels")]));
        assert!(!s.has(&[f("metadata")]));
        let key = PathElement::Key(vec![("name".into(), json!("a"))]);
        assert!(s.has(&[f("spec"), f("containers"), key.clone()]));
        assert!(s.has(&[f("spec"), f("containers"), key, f("image")]));
        assert!(s.has(&[f("x"), PathElement::Value(json!("b"))]));
        assert!(s.has(&[f("x"), PathElement::Index(3)]));
        assert_eq!(s.to_fields_v1(), v);
        assert_eq!(s.size(), 7);
    }

    #[test]
    fn set_algebra() {
        let a = Set::from_paths([&[f("a"), f("b")][..], &[f("a")][..], &[f("c")][..]]);
        let b = Set::from_paths([&[f("a")][..]]);
        assert_eq!(
            a.difference(&b).paths(),
            vec![vec![f("c")], vec![f("a"), f("b")]]
        );
        assert_eq!(a.recursive_difference(&b).paths(), vec![vec![f("c")]]);
        assert_eq!(a.intersection(&b).paths(), vec![vec![f("a")]]);
        assert_eq!(path_string(&[f("a"), PathElement::Index(1)]), ".a[1]");
    }
}
