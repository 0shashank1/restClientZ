//! HTTP execution layer.
//!
//! Every request goes through the [`Transport`] trait so the LSP and CLI can
//! be tested with a mock. This crate does not know about LSP or editor UI
//! concerns. Data types in [`model`] and the jar in [`cookie`] are pure; the
//! real transport is added in M4-T4.

#![forbid(unsafe_code)]

mod cookie;
mod error;
mod model;

pub use cookie::CookieJar;
pub use error::{SendError, SendErrorKind};
pub use model::{Header, PreparedRequest, ProxyConfig, RawResponse, SendOptions, Timing};

// The async `Transport` seam, mock and real reqwest implementation are added
// in M4-T3/M4-T4.
