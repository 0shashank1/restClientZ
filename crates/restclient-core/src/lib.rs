//! Pure core logic: variables, environments, request/response snapshots and
//! secret redaction.
//!
//! No I/O, network access, filesystem access or async runtime is allowed here
//! (see `AGENTS.md` §4). M3 adds the resolver, environment model and response
//! store as pure functions over caller-provided data and injectable providers.

#![forbid(unsafe_code)]

mod environment;
mod error;
mod request_var;
mod resolver;
mod response;
mod secret;
mod system;
mod value;

pub use environment::{merge_layers, Environment, EnvironmentSet};
pub use error::ResolveError;
pub use request_var::{
    parse_request_variable, resolve_request_variable, BodySelector, RequestVariable, Side,
};
pub use resolver::{Resolver, UnresolvedPolicy};
pub use response::{
    HeaderSnapshot, RequestSnapshot, ResponseSnapshot, ResponseStore, DEFAULT_MAX_RESPONSES,
};
pub use secret::{mask, redact_header_value, Sensitivity, MASK};
pub use system::{
    is_system_expression, resolve_system, DateTimeFormat, SystemProvider, SYSTEM_VARIABLES,
};
pub use value::ResolvedValue;
