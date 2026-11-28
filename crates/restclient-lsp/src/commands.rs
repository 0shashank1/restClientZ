//! Stable LSP command identifiers shared by capabilities, lenses and dispatch.

/// Sends one request selected by index or 1-based line.
pub const SEND: &str = "restclient.send";
/// Sends every request in a document.
pub const SEND_ALL: &str = "restclient.sendAll";
/// Cancels one in-flight request by id.
pub const CANCEL: &str = "restclient.cancel";
/// Copies one request as redacted cURL text.
pub const COPY_AS_CURL: &str = "restclient.copyAsCurl";
/// Opens the most recent response document for a request.
pub const OPEN_LAST_RESPONSE: &str = "restclient.openLastResponse";
/// Switches the active environment by name.
pub const SWITCH_ENVIRONMENT: &str = "restclient.switchEnvironment";

/// Commands advertised by the M6 server.
///
/// Environment switching and cache clearing arrive in M8, so they are not
/// advertised while they have no handler.
pub const M6_COMMANDS: [&str; 5] = [SEND, SEND_ALL, CANCEL, COPY_AS_CURL, OPEN_LAST_RESPONSE];

/// Builds the cancellation id for request `index` in `uri`.
///
/// The id is deterministic so a lens created before a send can cancel that
/// send after it starts. It contains no request values.
#[must_use]
pub fn request_id(uri: &str, index: usize) -> String {
    format!("{uri}#{index}")
}
