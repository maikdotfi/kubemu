//! Server-side apply: a port of `sigs.k8s.io/structured-merge-diff/v6`
//! (v6.4.2, ADR 0007, ADR 0025). Schemas are read through the
//! [`schema::Type`] trait, so built-in and CRD schemas plug in alike.

pub mod fieldpath;
pub mod merge;
pub mod schema;
pub mod typed;
pub mod value;

pub use fieldpath::{ManagedFields, Path, PathElement, Set, VersionedSet};
pub use merge::{Conflict, Conflicts, Error, Updater};
pub use schema::{Atom, ListType, MapType, Relationship, Scalar, Type};
