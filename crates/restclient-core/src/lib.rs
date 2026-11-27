//! Pure core logic: variables, environments, request/response snapshots and
//! secret redaction.
//!
//! No I/O, network access, filesystem access or async runtime is allowed here
//! (see `AGENTS.md` §4). M3 will add the resolver and response store.

#![forbid(unsafe_code)]
