//! `structured-merge-diff/schema`, read through a lookup: a [`Type`] is
//! a position in some schema that resolves to an [`Atom`] on demand. The
//! API server implements it over the built-in arena, and CRDs over their
//! structural schemas, so the merge code never sees where a schema lives
//! (ADR 0025, ADR 0026).

use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scalar {
    Numeric,
    String,
    Boolean,
    /// Any scalar (`int-or-string`, quantities, dates, other formats).
    Untyped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relationship {
    /// Replaced as a whole and owned by one manager.
    Atomic,
    /// The default for maps: each field owned on its own.
    Separable,
    /// Lists whose items are identified by keys or by value.
    Associative,
}

#[derive(Clone, Debug)]
pub struct ListType<T> {
    pub elem: T,
    pub rel: Relationship,
    /// Associative list keys (`x-kubernetes-list-map-keys`); empty for
    /// sets and atomic lists.
    pub keys: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct MapType<T> {
    /// The type of fields the schema doesn't declare; `None` when it
    /// allows none.
    pub elem: Option<T>,
    pub rel: Relationship,
}

/// What a type resolves to. Several parts are set for untyped values,
/// which take the part matching the value they hold.
#[derive(Clone, Debug)]
pub struct Atom<T> {
    pub scalar: Option<Scalar>,
    pub list: Option<ListType<T>>,
    pub map: Option<MapType<T>>,
}

/// A position in a schema.
pub trait Type: Clone + std::fmt::Debug {
    fn atom(&self) -> Atom<Self>;
    /// A field this map type declares (`Map.FindField`).
    fn field(&self, name: &str) -> Option<Self>;
    /// The `default` a declared field has, for list keys an item omits.
    fn field_default(&self, name: &str) -> Option<Value>;
    /// Whether this map type declares any fields.
    fn has_fields(&self) -> bool;
    /// Upstream's `__untyped_deduced_` type, or an inlined untyped
    /// scalar (`isUntypedDeducedRef`).
    fn is_deduced(&self) -> bool;
}

/// Which parts of an atom are in play after `deduceAtom`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Parts {
    pub scalar: bool,
    pub list: bool,
    pub map: bool,
}

/// What a walker does with a value: `handleAtom`'s choice.
pub(crate) enum Pick<T> {
    Scalar(Scalar),
    List(ListType<T>),
    Map(MapType<T>),
    Invalid,
}

impl<T: Clone> Atom<T> {
    /// `deduceAtom`: a value takes only the matching part when there is
    /// one.
    pub(crate) fn deduce(&self, v: Option<&Value>) -> Parts {
        let all = Parts {
            scalar: self.scalar.is_some(),
            list: self.list.is_some(),
            map: self.map.is_some(),
        };
        let only = |scalar, list, map| Parts { scalar, list, map };
        match v {
            Some(Value::Number(_) | Value::String(_) | Value::Bool(_)) if all.scalar => {
                only(true, false, false)
            }
            Some(Value::Array(_)) if all.list => only(false, true, false),
            Some(Value::Object(_)) if all.map => only(false, false, true),
            _ => all,
        }
    }

    /// `handleAtom`: map first, then scalar, then list.
    pub(crate) fn pick(&self, p: Parts) -> Pick<T> {
        if p.map
            && let Some(m) = &self.map
        {
            return Pick::Map(m.clone());
        }
        if p.scalar
            && let Some(s) = self.scalar
        {
            return Pick::Scalar(s);
        }
        if p.list
            && let Some(l) = &self.list
        {
            return Pick::List(l.clone());
        }
        Pick::Invalid
    }
}
