//! HTTP execution layer.
//!
//! Every request goes through the `Transport` trait (added in M4) so the LSP
//! and CLI can be tested with a mock. This crate does not know about LSP or
//! editor UI concerns.

#![forbid(unsafe_code)]
