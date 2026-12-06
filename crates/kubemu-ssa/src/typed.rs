//! `structured-merge-diff/typed`: values walked against their schema.
//! Each walker is a port of upstream's, including its quirks (errors of
//! list items dropped by `merge`, `null` left behind by `remove_items`),
//! because managed fields and apply results depend on them.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde_json::{Map, Value};

use crate::fieldpath::{Path, PathElement, Set};
use crate::schema::{ListType, MapType, Pick, Relationship, Scalar, Type};
use crate::value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidationError {
    pub path: String,
    pub message: String,
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.path.is_empty() {
            f.write_str(&self.message)
        } else {
            write!(f, "{}: {}", self.path, self.message)
        }
    }
}

/// `ValidationErrors`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Errors(pub Vec<ValidationError>);

impl fmt::Display for Errors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.len() == 1 {
            return write!(f, "{}", self.0[0]);
        }
        f.write_str("errors:")?;
        for e in &self.0 {
            write!(f, "\n  {e}")?;
        }
        Ok(())
    }
}

impl Errors {
    fn one(message: impl Into<String>) -> Self {
        Self(vec![ValidationError {
            path: String::new(),
            message: message.into(),
        }])
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn extend(&mut self, o: Errors) {
        self.0.extend(o.0);
    }

    /// Prefixes the errors' paths; `prefix` is formatted only when there
    /// are errors, since every visited node passes one (issue #49).
    fn with_prefix(mut self, prefix: impl fmt::Display) -> Self {
        if self.0.is_empty() {
            return self;
        }
        let prefix = prefix.to_string();
        for e in &mut self.0 {
            e.path = format!("{prefix}{}", e.path);
        }
        self
    }

    fn result(self) -> Result<(), Errors> {
        if self.0.is_empty() { Ok(()) } else { Err(self) }
    }
}

/// `%v` of a `value.Value` (a pointer to a struct holding the value).
fn v_fmt(v: &Value) -> String {
    format!("&{{{}}}", value::go_v(v))
}

/// `%#v` of the same.
fn sharp_v(v: &Value) -> String {
    fn inner(v: &Value) -> String {
        match v {
            Value::Null => "interface {}(nil)".into(),
            Value::String(s) => value::go_quote(s),
            Value::Array(items) => format!(
                "[]interface {{}}{{{}}}",
                items.iter().map(inner).collect::<Vec<_>>().join(", ")
            ),
            Value::Object(m) => format!(
                "map[string]interface {{}}{{{}}}",
                m.iter()
                    .map(|(k, v)| format!("{}:{}", value::go_quote(k), inner(v)))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            other => value::go_v(other),
        }
    }
    format!("&value.valueUnstructured{{Value:{}}}", inner(v))
}

fn atom_of<T: Type>(ty: Option<&T>) -> crate::schema::Atom<T> {
    match ty {
        Some(t) => t.atom(),
        None => crate::schema::Atom {
            scalar: None,
            list: None,
            map: None,
        },
    }
}

fn pick<T: Type>(ty: Option<&T>, v: Option<&Value>) -> Pick<T> {
    let a = atom_of(ty);
    let parts = a.deduce(v);
    a.pick(parts)
}

fn invalid_atom() -> Errors {
    Errors::one("schema error: invalid atom: inlined")
}

/// The type of a map's field: declared, else the map's element type.
fn field_type<T: Type>(ty: &T, m: &MapType<T>, key: &str) -> Option<T> {
    ty.field(key).or_else(|| m.elem.clone())
}

/// `listItemToPathElement`.
pub(crate) fn list_item_pe<T: Type>(t: &ListType<T>, child: &Value) -> Result<PathElement, String> {
    if t.rel != Relationship::Associative {
        return Err("invalid indexing of non-associative list".into());
    }
    if t.keys.is_empty() {
        return match child {
            Value::Object(_) => {
                Err("associative list without keys has an element that's a map type".into())
            }
            Value::Array(_) => Err("not supported: associative list with lists as elements".into()),
            Value::Null => {
                Err("associative list without keys has an element that's an explicit null".into())
            }
            v => Ok(PathElement::Value(v.clone())),
        };
    }
    let m = match child {
        Value::Null => return Err("associative list with keys may not have a null element".into()),
        Value::Object(m) => m,
        _ => return Err("associative list with keys may not have non-map elements".into()),
    };
    let mut kv: Vec<(String, Value)> = Vec::new();
    for k in &t.keys {
        if let Some(v) = m.get(k) {
            kv.push((k.clone(), v.clone()));
        } else {
            if t.elem.atom().map.is_none() {
                return Err(format!(
                    "couldn't find default value for {k}: associative list may not have non-map types"
                ));
            }
            if let Some(d) = t.elem.field_default(k) {
                kv.push((k.clone(), d));
            }
        }
    }
    if kv.is_empty() {
        let keys: Vec<String> = t.keys.iter().map(|k| value::go_quote(k)).collect();
        return Err(format!(
            "associative list with keys has an element that omits all key fields [{}] (and doesn't have default values for any key fields)",
            keys.join(" ")
        ));
    }
    kv.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(PathElement::Key(kv))
}

fn validate_scalar(t: Scalar, v: Option<&Value>, prefix: &str) -> Errors {
    let Some(v) = v else {
        return Errors::default();
    };
    let bad = match t {
        _ if v.is_null() => None,
        Scalar::Numeric if !v.is_number() => Some(format!(
            "{prefix}expected numeric (int or float), got {}",
            value::go_type(v)
        )),
        Scalar::String if !v.is_string() => {
            Some(format!("{prefix}expected string, got {}", sharp_v(v)))
        }
        Scalar::Boolean if !v.is_boolean() => {
            Some(format!("{prefix}expected boolean, got {}", v_fmt(v)))
        }
        Scalar::Untyped if v.is_array() || v.is_object() => {
            Some(format!("{prefix}expected any scalar, got {}", v_fmt(v)))
        }
        _ => None,
    };
    bad.map(Errors::one).unwrap_or_default()
}

// --- Validate ---------------------------------------------------------------

/// `TypedValue.Validate`: the value matches its schema.
pub fn validate<T: Type>(v: &Value, ty: &T, allow_duplicates: bool) -> Result<(), Errors> {
    validate_at(v, Some(ty), allow_duplicates).result()
}

fn validate_at<T: Type>(v: &Value, ty: Option<&T>, dup: bool) -> Errors {
    match pick(ty, Some(v)) {
        Pick::Scalar(s) => validate_scalar(s, Some(v), ""),
        Pick::List(t) => match v {
            Value::Null => Errors::default(),
            Value::Array(items) => validate_list(&t, items, dup),
            v => Errors::one(format!("expected list, got {}", v_fmt(v))),
        },
        Pick::Map(t) => match v {
            Value::Null => Errors::default(),
            Value::Object(m) => validate_map(ty.expect("a map has a type"), &t, m, dup),
            v => Errors::one(format!("expected map, got {}", v_fmt(v))),
        },
        Pick::Invalid => invalid_atom(),
    }
}

fn validate_list<T: Type>(t: &ListType<T>, items: &[Value], dup: bool) -> Errors {
    let mut errs = Errors::default();
    let mut seen = BTreeSet::new();
    for (i, child) in items.iter().enumerate() {
        let pe = if t.rel != Relationship::Associative {
            PathElement::Index(i as i64)
        } else {
            match list_item_pe(t, child) {
                Ok(pe) => pe,
                Err(e) => {
                    errs.0.push(ValidationError {
                        path: String::new(),
                        message: format!("element {i}: {e}"),
                    });
                    return errs;
                }
            }
        };
        if t.rel == Relationship::Associative {
            if seen.contains(&pe) && !dup {
                errs.0.push(ValidationError {
                    path: String::new(),
                    message: format!("duplicate entries for key {pe}"),
                });
            }
            seen.insert(pe.clone());
        }
        errs.extend(validate_at(child, Some(&t.elem), dup).with_prefix(&pe));
    }
    errs
}

fn validate_map<T: Type>(ty: &T, t: &MapType<T>, m: &Map<String, Value>, dup: bool) -> Errors {
    let mut errs = Errors::default();
    for (k, v) in m {
        let pe = || PathElement::Field(k.clone());
        let Some(ft) = field_type(ty, t, k) else {
            errs.0.push(ValidationError {
                path: pe().to_string(),
                message: "field not declared in schema".into(),
            });
            return errs;
        };
        let e = validate_at(v, Some(&ft), dup);
        if !e.is_empty() {
            errs.extend(e.with_prefix(pe()));
        }
    }
    errs
}

// --- ToFieldSet -------------------------------------------------------------

/// `TypedValue.ToFieldSet`: every leaf and every item the value sets.
pub fn to_field_set<T: Type>(v: &Value, ty: &T) -> Result<Set, Errors> {
    let mut set = Set::new();
    let errs = fs_at(v, Some(ty), &mut Vec::new(), &mut set);
    errs.result().map(|()| set)
}

fn fs_at<T: Type>(v: &Value, ty: Option<&T>, path: &mut Path, set: &mut Set) -> Errors {
    match pick(ty, Some(v)) {
        Pick::Scalar(_) => {
            set.insert(path);
            Errors::default()
        }
        Pick::List(t) => {
            if t.rel == Relationship::Atomic {
                set.insert(path);
                return Errors::default();
            }
            let Value::Array(items) = v else {
                return Errors::default();
            };
            let mut errs = Errors::default();
            let pes: Vec<Option<PathElement>> =
                items.iter().map(|c| list_item_pe(&t, c).ok()).collect();
            let mut seen = BTreeSet::new();
            let mut dups = BTreeSet::new();
            for pe in pes.iter().flatten() {
                if !seen.insert(pe.clone()) && dups.insert(pe.clone()) {
                    path.push(pe.clone());
                    set.insert(path);
                    path.pop();
                }
            }
            for (child, pe) in items.iter().zip(pes) {
                let Some(pe) = pe else { continue };
                if dups.contains(&pe) {
                    continue;
                }
                path.push(pe);
                errs.extend(fs_at(child, Some(&t.elem), path, set));
                set.insert(path);
                path.pop();
            }
            errs
        }
        Pick::Map(t) => {
            if t.rel == Relationship::Atomic {
                set.insert(path);
                return Errors::default();
            }
            let Value::Object(m) = v else {
                return Errors::default();
            };
            let ty = ty.expect("a map has a type");
            let mut errs = Errors::default();
            for (k, val) in m {
                path.push(PathElement::Field(k.clone()));
                let declared = ty.field(k);
                let ft = declared.clone().or_else(|| t.elem.clone());
                errs.extend(fs_at(val, ft.as_ref(), path, set));
                let empty_map = val.as_object().is_some_and(Map::is_empty);
                if val.is_null() || empty_map || declared.is_none() {
                    set.insert(path);
                }
                path.pop();
            }
            errs
        }
        Pick::Invalid => invalid_atom(),
    }
}

// --- Compare ----------------------------------------------------------------

/// What changed from one value to another.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Comparison {
    pub removed: Set,
    pub modified: Set,
    pub added: Set,
}

impl Comparison {
    pub fn is_same(&self) -> bool {
        self.removed.empty() && self.modified.empty() && self.added.empty()
    }

    /// `FilterFields` with an exclude filter (reset fields).
    pub fn exclude(&mut self, fields: &Set) {
        self.removed = self.removed.recursive_difference(fields);
        self.modified = self.modified.recursive_difference(fields);
        self.added = self.added.recursive_difference(fields);
    }
}

/// `TypedValue.Compare`.
pub fn compare<T: Type>(lhs: &Value, rhs: &Value, ty: &T) -> Result<Comparison, Errors> {
    let mut c = Comparison::default();
    let errs = cmp_at(&mut c, &mut Vec::new(), Some(ty), Some(lhs), Some(rhs));
    errs.result().map(|()| c)
}

fn cmp_at<T: Type>(
    c: &mut Comparison,
    path: &mut Path,
    ty: Option<&T>,
    lhs: Option<&Value>,
    rhs: Option<&Value>,
) -> Errors {
    if lhs.is_none() && rhs.is_none() {
        return Errors::one("at least one of lhs and rhs must be provided");
    }
    let a = atom_of(ty);
    let (pl, pr) = (a.deduce(lhs), a.deduce(rhs));
    let mut in_leaf = false;
    let mut errs = Errors::default();
    if rhs.is_none() {
        errs.extend(cmp_handle(c, path, ty, a.pick(pl), lhs, rhs, &mut in_leaf));
    } else if lhs.is_none() || pl == pr {
        errs.extend(cmp_handle(c, path, ty, a.pick(pr), lhs, rhs, &mut in_leaf));
    } else {
        let mut copy_leaf = in_leaf;
        errs.extend(cmp_handle(
            c,
            path,
            ty,
            a.pick(pl),
            lhs,
            rhs,
            &mut copy_leaf,
        ));
        errs.extend(cmp_handle(c, path, ty, a.pick(pr), lhs, rhs, &mut in_leaf));
    }
    if !in_leaf {
        if lhs.is_none() {
            c.added.insert(path);
        } else if rhs.is_none() {
            c.removed.insert(path);
        }
    }
    errs
}

fn cmp_leaf(
    c: &mut Comparison,
    path: &Path,
    lhs: Option<&Value>,
    rhs: Option<&Value>,
    in_leaf: &mut bool,
) {
    if *in_leaf {
        return;
    }
    *in_leaf = true;
    match (lhs, rhs) {
        (None, _) => c.added.insert(path),
        (_, None) => c.removed.insert(path),
        (Some(l), Some(r)) if !value::equals(r, l) => c.modified.insert(path),
        _ => {}
    }
}

fn cmp_handle<T: Type>(
    c: &mut Comparison,
    path: &mut Path,
    ty: Option<&T>,
    p: Pick<T>,
    lhs: Option<&Value>,
    rhs: Option<&Value>,
    in_leaf: &mut bool,
) -> Errors {
    match p {
        Pick::Scalar(s) => {
            let mut le = validate_scalar(s, lhs, "lhs: ");
            let re = validate_scalar(s, rhs, "rhs: ");
            if !le.is_empty() && !re.is_empty() {
                le.extend(re);
                return le;
            }
            cmp_leaf(c, path, lhs, rhs, in_leaf);
            Errors::default()
        }
        Pick::List(t) => {
            let l = lhs.and_then(Value::as_array);
            let r = rhs.and_then(Value::as_array);
            let empty = l.is_none_or(Vec::is_empty) && r.is_none_or(Vec::is_empty);
            if t.rel == Relationship::Atomic || empty {
                cmp_leaf(c, path, lhs, rhs, in_leaf);
                return Errors::default();
            }
            if l.is_none() && r.is_none() {
                return Errors::default();
            }
            cmp_list(c, path, &t, l.map(Vec::as_slice), r.map(Vec::as_slice))
        }
        Pick::Map(t) => {
            let l = lhs.and_then(Value::as_object);
            let r = rhs.and_then(Value::as_object);
            let empty = l.is_none_or(Map::is_empty) && r.is_none_or(Map::is_empty);
            if t.rel == Relationship::Atomic || empty {
                cmp_leaf(c, path, lhs, rhs, in_leaf);
                return Errors::default();
            }
            if l.is_none() && r.is_none() {
                return Errors::default();
            }
            let ty = ty.expect("a map has a type");
            let mut errs = Errors::default();
            for k in union_keys(l, r) {
                let ft = field_type(ty, &t, k);
                path.push(PathElement::Field(k.clone()));
                let pe = path.last().cloned().expect("just pushed");
                errs.extend(
                    cmp_at(
                        c,
                        path,
                        ft.as_ref(),
                        l.and_then(|m| m.get(k)),
                        r.and_then(|m| m.get(k)),
                    )
                    .with_prefix(&pe),
                );
                path.pop();
            }
            errs
        }
        Pick::Invalid => invalid_atom(),
    }
}

fn union_keys<'a>(
    l: Option<&'a Map<String, Value>>,
    r: Option<&'a Map<String, Value>>,
) -> Vec<&'a String> {
    let mut keys: Vec<&String> = l.into_iter().chain(r).flat_map(|m| m.keys()).collect();
    keys.sort();
    keys.dedup();
    keys
}

fn cmp_list<T: Type>(
    c: &mut Comparison,
    path: &mut Path,
    t: &ListType<T>,
    l: Option<&[Value]>,
    r: Option<&[Value]>,
) -> Errors {
    let mut errs = Errors::default();
    let mut all: Vec<PathElement> = Vec::new();
    let mut lv: BTreeMap<PathElement, Vec<&Value>> = BTreeMap::new();
    for (i, child) in l.unwrap_or_default().iter().enumerate() {
        match list_item_pe(t, child) {
            Err(e) => errs.0.push(ValidationError {
                path: String::new(),
                message: format!("element {i}: {e}"),
            }),
            Ok(pe) => match lv.get_mut(&pe) {
                Some(xs) => xs.push(child),
                None => {
                    lv.insert(pe.clone(), vec![child]);
                    all.push(pe);
                }
            },
        }
    }
    let mut rv: BTreeMap<PathElement, Vec<&Value>> = BTreeMap::new();
    for (i, child) in r.unwrap_or_default().iter().enumerate() {
        match list_item_pe(t, child) {
            Err(e) => errs.0.push(ValidationError {
                path: String::new(),
                message: format!("element {i}: {e}"),
            }),
            Ok(pe) => match rv.get_mut(&pe) {
                Some(xs) => xs.push(child),
                None => {
                    rv.insert(pe.clone(), vec![child]);
                    if !lv.contains_key(&pe) {
                        all.push(pe);
                    }
                }
            },
        }
    }
    for pe in all {
        let ll = lv.get(&pe).cloned().unwrap_or_default();
        let rl = rv.get(&pe).cloned().unwrap_or_default();
        fn item<T: Type>(
            c: &mut Comparison,
            path: &mut Path,
            t: &ListType<T>,
            pe: &PathElement,
            lc: Option<&Value>,
            rc: Option<&Value>,
        ) -> Errors {
            path.push(pe.clone());
            let e = cmp_at(c, path, Some(&t.elem), lc, rc).with_prefix(pe);
            path.pop();
            e
        }
        match (ll.len(), rl.len()) {
            (0, 0) => return errs,
            (a, b) if a <= 1 && b <= 1 => errs.extend(item(
                c,
                path,
                t,
                &pe,
                ll.first().copied(),
                rl.first().copied(),
            )),
            (a, b) if a >= 2 && b >= 2 => {
                let same = a == b && ll.iter().zip(&rl).all(|(x, y)| value::equals(x, y));
                if !same {
                    path.push(pe.clone());
                    c.modified.insert(path);
                    path.pop();
                }
            }
            (a, _) if a >= 2 => {
                if let Some(r0) = rl.first() {
                    errs.extend(item(c, path, t, &pe, None, Some(r0)));
                }
                path.push(pe.clone());
                c.removed.insert(path);
                path.pop();
            }
            _ => {
                if let Some(l0) = ll.first() {
                    errs.extend(item(c, path, t, &pe, Some(l0), None));
                }
                path.push(pe.clone());
                c.added.insert(path);
                path.pop();
            }
        }
    }
    errs
}

// --- Merge ------------------------------------------------------------------

/// `TypedValue.Merge`: `rhs` laid over `lhs`, keeping `rhs` at leaves.
pub fn merge<T: Type>(lhs: &Value, rhs: &Value, ty: &T) -> Result<Value, Errors> {
    let (out, errs) = merge_at(Some(ty), Some(lhs), Some(rhs));
    errs.result().map(|()| out.unwrap_or(Value::Null))
}

fn merge_at<T: Type>(
    ty: Option<&T>,
    lhs: Option<&Value>,
    rhs: Option<&Value>,
) -> (Option<Value>, Errors) {
    if lhs.is_none() && rhs.is_none() {
        return (
            None,
            Errors::one("at least one of lhs and rhs must be provided"),
        );
    }
    let a = atom_of(ty);
    let (pl, pr) = (a.deduce(lhs), a.deduce(rhs));
    let mut out = None;
    let mut in_leaf = false;
    let mut errs = Errors::default();
    if rhs.is_none() {
        errs.extend(merge_handle(
            ty,
            a.pick(pl),
            lhs,
            rhs,
            &mut out,
            &mut in_leaf,
        ));
    } else if lhs.is_none() || pl == pr {
        errs.extend(merge_handle(
            ty,
            a.pick(pr),
            lhs,
            rhs,
            &mut out,
            &mut in_leaf,
        ));
    } else {
        let (mut o2, mut l2) = (out.clone(), in_leaf);
        errs.extend(merge_handle(ty, a.pick(pl), lhs, rhs, &mut o2, &mut l2));
        errs.extend(merge_handle(
            ty,
            a.pick(pr),
            lhs,
            rhs,
            &mut out,
            &mut in_leaf,
        ));
    }
    (out, errs)
}

fn merge_leaf(
    lhs: Option<&Value>,
    rhs: Option<&Value>,
    out: &mut Option<Value>,
    in_leaf: &mut bool,
) {
    if *in_leaf {
        return;
    }
    *in_leaf = true;
    *out = rhs.or(lhs).cloned();
}

fn merge_handle<T: Type>(
    ty: Option<&T>,
    p: Pick<T>,
    lhs: Option<&Value>,
    rhs: Option<&Value>,
    out: &mut Option<Value>,
    in_leaf: &mut bool,
) -> Errors {
    match p {
        Pick::Scalar(s) => {
            let mut le = validate_scalar(s, lhs, "lhs: ");
            let re = validate_scalar(s, rhs, "rhs: ");
            if !le.is_empty() && !re.is_empty() {
                le.extend(re);
                return le;
            }
            merge_leaf(lhs, rhs, out, in_leaf);
            Errors::default()
        }
        Pick::List(t) => {
            let l = lhs.and_then(Value::as_array);
            let r = rhs.and_then(Value::as_array);
            let empty = l.is_none_or(Vec::is_empty) && r.is_none_or(Vec::is_empty);
            if t.rel == Relationship::Atomic || empty {
                merge_leaf(lhs, rhs, out, in_leaf);
                return Errors::default();
            }
            if l.is_none() && r.is_none() {
                return Errors::default();
            }
            merge_list(&t, l.map(Vec::as_slice), r.map(Vec::as_slice), out)
        }
        Pick::Map(t) => {
            let l = lhs.and_then(Value::as_object);
            let r = rhs.and_then(Value::as_object);
            let empty = l.is_none_or(Map::is_empty) && r.is_none_or(Map::is_empty);
            if t.rel == Relationship::Atomic || empty {
                merge_leaf(lhs, rhs, out, in_leaf);
                return Errors::default();
            }
            if l.is_none() && r.is_none() {
                return Errors::default();
            }
            let ty = ty.expect("a map has a type");
            let mut errs = Errors::default();
            let mut m = Map::new();
            for k in union_keys(l, r) {
                let ft = field_type(ty, &t, k);
                let (o, e) = merge_at(
                    ft.as_ref(),
                    l.and_then(|m| m.get(k)),
                    r.and_then(|m| m.get(k)),
                );
                if !e.is_empty() {
                    errs.extend(e.with_prefix(PathElement::Field(k.clone())));
                }
                if let Some(o) = o {
                    m.insert(k.clone(), o);
                }
            }
            if !m.is_empty() {
                *out = Some(Value::Object(m));
            }
            errs
        }
        Pick::Invalid => invalid_atom(),
    }
}

/// `indexListPathElements`: path elements in order, and the item each
/// one names (`null` for a duplicate).
fn index_list<'a, T: Type>(
    t: &ListType<T>,
    list: &'a [Value],
    allow_dups: bool,
) -> (
    Vec<PathElement>,
    BTreeMap<PathElement, Option<&'a Value>>,
    Errors,
) {
    let mut errs = Errors::default();
    let mut observed: BTreeMap<PathElement, Option<&Value>> = BTreeMap::new();
    let mut pes = Vec::new();
    for (i, child) in list.iter().enumerate() {
        let pe = match list_item_pe(t, child) {
            Ok(pe) => pe,
            Err(e) => {
                errs.0.push(ValidationError {
                    path: String::new(),
                    message: format!("element {i}: {e}"),
                });
                continue;
            }
        };
        let found = observed.contains_key(&pe);
        if found && !allow_dups {
            errs.0.push(ValidationError {
                path: String::new(),
                message: format!("duplicate entries for key {pe}"),
            });
            continue;
        } else if !found {
            observed.insert(pe.clone(), Some(child));
        } else {
            observed.insert(pe.clone(), None);
        }
        pes.push(pe);
    }
    (pes, observed, errs)
}

static NULL: Value = Value::Null;

fn merge_list<T: Type>(
    t: &ListType<T>,
    l: Option<&[Value]>,
    r: Option<&[Value]>,
    out: &mut Option<Value>,
) -> Errors {
    let (lhs, rhs) = (l.unwrap_or_default(), r.unwrap_or_default());
    let mut errs = Errors::default();
    let (rpes, obs_r, re) = index_list(t, rhs, false);
    errs.extend(re);
    let (lpes, obs_l, le) = index_list(t, lhs, true);
    errs.extend(le);
    if !errs.is_empty() {
        return errs;
    }
    // A duplicated item is observed as an explicit null.
    fn get<'v>(
        m: &BTreeMap<PathElement, Option<&'v Value>>,
        pe: &PathElement,
    ) -> Option<&'v Value> {
        m.get(pe).map(|v| v.unwrap_or(&NULL))
    }
    let mut shared: std::collections::VecDeque<&PathElement> =
        rpes.iter().filter(|pe| obs_l.contains_key(*pe)).collect();
    let mut next_shared = shared.pop_front();
    let mut merged_rhs: BTreeSet<PathElement> = BTreeSet::new();
    let mut items = Vec::new();
    // Errors of list items are dropped, as upstream's shadowed `errs`.
    let item = |items: &mut Vec<Value>, lc: Option<&Value>, rc: Option<&Value>| {
        if let (Some(o), _) = merge_at(Some(&t.elem), lc, rc) {
            items.push(o);
        }
    };
    let (ll, rl) = (lpes.len(), rpes.len());
    let (mut li, mut ri) = (0, 0);
    while li < ll || ri < rl {
        if li < ll && ri < rl {
            let pe = &lpes[li];
            if *pe == rpes[ri] {
                merged_rhs.insert(pe.clone());
                item(&mut items, get(&obs_l, pe), get(&obs_r, pe));
                li += 1;
                ri += 1;
                next_shared = shared.pop_front();
                continue;
            }
            if obs_r.contains_key(pe) && next_shared.is_some_and(|n| n != &lpes[li]) {
                li += 1;
                continue;
            }
        }
        if li < ll {
            let pe = &lpes[li];
            if !obs_r.contains_key(pe) {
                item(&mut items, Some(&lhs[li]), None);
                li += 1;
                continue;
            } else if merged_rhs.contains(pe) {
                li += 1;
            }
        }
        if ri < rl {
            let pe = &rpes[ri];
            merged_rhs.insert(pe.clone());
            item(&mut items, get(&obs_l, pe), get(&obs_r, pe));
            ri += 1;
            if next_shared.is_some_and(|n| n == pe) {
                next_shared = shared.pop_front();
            }
        }
    }
    if !items.is_empty() {
        *out = Some(Value::Array(items));
    }
    errs
}

// --- RemoveItems / ExtractItems ---------------------------------------------

/// `TypedValue.RemoveItems`.
pub fn remove_items<T: Type>(v: &Value, items: &Set, ty: &T) -> Value {
    remove_at(v, items, Some(ty), false)
}

/// `TypedValue.ExtractItems` (without key fields appended).
pub fn extract_items<T: Type>(v: &Value, items: &Set, ty: &T) -> Value {
    remove_at(v, items, Some(ty), true)
}

fn remove_at<T: Type>(v: &Value, to_remove: &Set, ty: Option<&T>, extract: bool) -> Value {
    let out = match pick(ty, Some(v)) {
        Pick::Scalar(_) => Some(v.clone()),
        Pick::List(t) => remove_list(v, to_remove, &t, extract),
        Pick::Map(t) => remove_map(v, to_remove, ty.expect("a map has a type"), &t, extract),
        Pick::Invalid => None,
    };
    out.unwrap_or(Value::Null)
}

fn remove_list<T: Type>(
    v: &Value,
    to_remove: &Set,
    t: &ListType<T>,
    extract: bool,
) -> Option<Value> {
    let items = v.as_array()?;
    if items.is_empty() || t.rel == Relationship::Atomic {
        return extract.then(|| v.clone());
    }
    let mut new = Vec::new();
    for item in items {
        let pe = list_item_pe(t, item).ok();
        let exact = pe.as_ref().is_some_and(|pe| to_remove.members.contains(pe));
        let sub = pe
            .as_ref()
            .and_then(|pe| to_remove.with_prefix(pe))
            .filter(|s| !s.empty());
        let item = match sub {
            Some(s) => remove_at(item, s, Some(&t.elem), extract),
            None => item.clone(),
        };
        if extract {
            if exact || sub.is_some() {
                new.push(item);
            }
        } else if !exact {
            new.push(item);
        }
    }
    (!new.is_empty()).then_some(Value::Array(new))
}

fn remove_map<T: Type>(
    v: &Value,
    to_remove: &Set,
    ty: &T,
    t: &MapType<T>,
    extract: bool,
) -> Option<Value> {
    let m = v.as_object()?;
    if m.is_empty() || t.rel == Relationship::Atomic {
        return extract.then(|| v.clone());
    }
    let mut new = Map::new();
    for (k, val) in m {
        let pe = PathElement::Field(k.clone());
        let ft = field_type(ty, t, k);
        if to_remove.members.contains(&pe) {
            if extract {
                new.insert(k.clone(), remove_at(val, to_remove, ft.as_ref(), extract));
            }
            continue;
        }
        let val = match to_remove.with_prefix(&pe).filter(|s| !s.empty()) {
            Some(s) => remove_at(val, s, ft.as_ref(), extract),
            None if extract => continue,
            None => val.clone(),
        };
        new.insert(k.clone(), val);
    }
    (!new.is_empty()).then_some(Value::Object(new))
}

// --- ReconcileFieldSetWithSchema -------------------------------------------

/// `ReconcileFieldSetWithSchema`: a set recorded before a field became
/// atomic owns the atomic field as a whole. `None` when nothing changes.
pub fn reconcile_field_set<T: Type>(set: &Set, ty: &T) -> Option<Set> {
    let mut acc = (None::<Set>, None::<Set>);
    reconcile_at(Some(set), ty, &mut Vec::new(), false, &mut acc);
    let (remove, add) = acc;
    if remove.is_none() && add.is_none() {
        return None;
    }
    let mut out = set.clone();
    if let Some(r) = remove {
        out = out.recursive_difference(&r);
    }
    if let Some(a) = add {
        out = out.union(&a);
    }
    Some(out)
}

type Acc = (Option<Set>, Option<Set>);

fn mark_atomic(path: &Path, acc: &mut Acc) {
    let one = Set::from_paths([path.as_slice()]);
    for slot in [&mut acc.0, &mut acc.1] {
        *slot = Some(match slot.take() {
            Some(s) => s.union(&one),
            None => one.clone(),
        });
    }
}

fn reconcile_at<T: Type>(
    set: Option<&Set>,
    ty: &T,
    path: &mut Path,
    is_atomic: bool,
    acc: &mut Acc,
) {
    let a = ty.atom();
    if let Some(m) = &a.map {
        if !ty.has_fields() && m.elem.as_ref().is_some_and(Type::is_deduced) {
            return;
        }
        if !is_atomic && m.rel == Relationship::Atomic {
            if set.is_some_and(|s| s.size() > 0) {
                mark_atomic(path, acc);
            }
            return;
        }
        if let Some(s) = set {
            reconcile_items(s, path, acc, |pe| match pe {
                PathElement::Field(f) => ty.field(f).or_else(|| m.elem.clone()),
                _ => m.elem.clone(),
            });
        }
    } else if a.scalar.is_some() {
    } else if let Some(l) = &a.list {
        if !is_atomic && l.rel == Relationship::Atomic {
            mark_atomic(path, acc);
            return;
        }
        if let Some(s) = set {
            reconcile_items(s, path, acc, |_| Some(l.elem.clone()));
        }
    }
}

fn reconcile_items<T: Type>(
    s: &Set,
    path: &mut Path,
    acc: &mut Acc,
    child_ty: impl Fn(&PathElement) -> Option<T>,
) {
    let mut handle = |pe: &PathElement, member: bool, acc: &mut Acc| {
        let Some(ct) = child_ty(pe) else { return };
        let child = s.children.get(pe);
        path.push(pe.clone());
        reconcile_at(child, &ct, path, member && child.is_none(), acc);
        path.pop();
    };
    for pe in s.children.keys() {
        if !s.members.contains(pe) {
            handle(pe, false, acc);
        }
    }
    for pe in &s.members {
        handle(pe, true, acc);
    }
}
