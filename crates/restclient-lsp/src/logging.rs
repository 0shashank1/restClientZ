//! stderr-only `tracing` setup for the language server.

use anyhow::Context as _;
use tracing_subscriber::{fmt, EnvFilter};

/// Default filter used when `RESTCLIENT_LOG` is not set.
pub const DEFAULT_LOG_FILTER: &str = "info";

/// Reads the configured log directive, falling back to [`DEFAULT_LOG_FILTER`].
#[must_use]
pub fn log_filter() -> String {
    std::env::var("RESTCLIENT_LOG").unwrap_or_else(|_| DEFAULT_LOG_FILTER.to_owned())
}

/// Installs the process-wide subscriber, writing every log record to stderr.
///
/// stdout is never touched so it remains a clean LSP message stream.
///
/// # Errors
///
/// Returns an error if `RESTCLIENT_LOG` is not a valid `EnvFilter` directive or
/// if a subscriber was already installed.
pub fn init_logging() -> anyhow::Result<()> {
    let filter = EnvFilter::try_new(log_filter()).context("invalid RESTCLIENT_LOG directive")?;
    fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .try_init()
        .map_err(|err| anyhow::anyhow!("failed to install tracing subscriber: {err}"))
}

#[cfg(test)]
mod tests {
    use super::log_filter;

    #[test]
    fn default_filter_is_used_without_configuration() {
        // Other tests in this process must not mutate RESTCLIENT_LOG.
        if std::env::var_os("RESTCLIENT_LOG").is_none() {
            assert_eq!(log_filter(), "info");
        }
    }
}
