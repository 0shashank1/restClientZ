//! HTTP execution layer.
//!
//! Every request goes through the [`Transport`] trait so the LSP and CLI can
//! be tested with a mock. This crate does not know about LSP or editor UI
//! concerns. The data types (such as [`PreparedRequest`]) and the [`CookieJar`]
//! are pure; [`ReqwestTransport`] is the native implementation built on reqwest
//! with rustls.

#![forbid(unsafe_code)]

mod cookie;
mod curl;
mod digest;
mod error;
mod model;
mod prepare;
mod reqwest_transport;
mod response_format;
mod transport;

pub use cookie::CookieJar;
pub use curl::to_curl;
pub use error::{SendError, SendErrorKind};
pub use model::{Header, PreparedRequest, ProxyConfig, RawResponse, SendOptions, Timing};
pub use prepare::{FileReader, FsFileReader, PrepareError, PreparedSend, RequestPreparer};
pub use reqwest_transport::ReqwestTransport;
pub use response_format::{
    body_summary, format_httpresp, format_response, format_response_with_name, human_size,
    InvalidResponseFormat, ResponseFormat,
};
pub use transport::{cancelled, enforce_body_limit, MockTransport, SharedTransport, Transport};
