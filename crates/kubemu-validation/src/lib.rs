//! Defaulting and validation, ported from upstream only where users observe
//! them, each rule checked against the Go oracle (ADR 0013). Plus
//! `resource.Quantity`, which both need.
//!
//! Everything here is a pure function of JSON objects: core code, run under
//! DST.

mod admission;
mod apiregistration;
mod autoscaling;
pub mod crd_cel;
pub mod cron;
pub mod defaults;
pub mod field;
mod image;
pub mod meta;
pub mod networking;
mod pod_update;
pub mod policy;
pub mod quantity;
pub mod storage;
pub mod structural;
pub mod validation;
mod workloads;

pub use defaults::default;
pub use field::Cause;
pub use validation::{validate, validate_status_update, validate_update};
