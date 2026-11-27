//! I/O-backed inputs for core system variables.
//!
//! `restclient-core` stays pure by receiving clock, RNG and environment values
//! from this provider. Only the CLI owns the real process environment and
//! filesystem-derived dotenv values.

use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use restclient_core::SystemProvider;

/// Supplies system variables from the CLI process.
#[derive(Debug)]
pub(crate) struct CliSystemProvider {
    dotenv: BTreeMap<String, String>,
    state: AtomicU64,
}

impl CliSystemProvider {
    /// Creates a provider using `dotenv` for `$dotenv` lookups.
    #[must_use]
    pub(crate) fn new(dotenv: BTreeMap<String, String>) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let seed =
            u64::try_from(nanos).unwrap_or(0x9e37_79b9_7f4a_7c15) ^ u64::from(std::process::id());
        Self {
            dotenv,
            state: AtomicU64::new(seed),
        }
    }
}

impl SystemProvider for CliSystemProvider {
    fn unix_timestamp(&self) -> i64 {
        match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(duration) => i64::try_from(duration.as_secs()).unwrap_or(0),
            Err(_) => 0,
        }
    }

    fn local_offset_seconds(&self) -> i32 {
        // The CLI formats local datetimes in UTC; no timezone dependency is
        // needed for the P0 system variables.
        0
    }

    fn random_u64(&self) -> u64 {
        let mut value = self
            .state
            .fetch_add(0x9e37_79b9_7f4a_7c15, Ordering::Relaxed);
        value ^= value << 13;
        value ^= value >> 7;
        value ^= value << 17;
        value
    }

    fn process_env(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }

    fn dotenv(&self, name: &str) -> Option<String> {
        self.dotenv.get(name).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::CliSystemProvider;
    use restclient_core::SystemProvider;

    #[test]
    fn provider_reads_dotenv_and_yields_distinct_random_values() {
        let provider = CliSystemProvider::new(std::collections::BTreeMap::from([(
            "KEY".to_owned(),
            "value".to_owned(),
        )]));
        assert_eq!(provider.dotenv("KEY").as_deref(), Some("value"));
        assert_eq!(provider.dotenv("MISSING"), None);
        assert_ne!(provider.random_u64(), provider.random_u64());
        assert!(provider.unix_timestamp() > 0);
    }
}
