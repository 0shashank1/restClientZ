//! System variables such as `{{$guid}}` and `{{$timestamp}}`.
//!
//! Time, randomness and environment values are supplied by a caller-provided
//! [`SystemProvider`]; this module keeps formatting and validation pure and
//! deterministic in tests.

use crate::{ResolveError, ResolvedValue, Sensitivity};

/// Supplies the I/O-derived inputs needed by system variables.
///
/// Implementations live outside `restclient-core` (the LSP and CLI) so this
/// crate never reads a clock, an RNG or the process environment itself.
pub trait SystemProvider {
    /// Current Unix time in seconds.
    fn unix_timestamp(&self) -> i64;
    /// Local UTC offset in seconds, used by `$localDatetime`.
    fn local_offset_seconds(&self) -> i32;
    /// A random 64-bit value, used by `$guid` and `$randomInt`.
    fn random_u64(&self) -> u64;
    /// Looks up a variable from the process environment.
    fn process_env(&self, name: &str) -> Option<String>;
    /// Looks up a variable from a loaded dotenv file.
    fn dotenv(&self, name: &str) -> Option<String>;
}

/// Supported date/time layouts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DateTimeFormat {
    /// RFC 1123, for example `Thu, 01 Jan 1970 00:00:00 GMT`.
    Rfc1123,
    /// ISO 8601, for example `1970-01-01T00:00:00+00:00`.
    Iso8601,
}

impl DateTimeFormat {
    fn parse(token: &str) -> Result<Self, ResolveError> {
        match token {
            "rfc1123" => Ok(Self::Rfc1123),
            "iso8601" => Ok(Self::Iso8601),
            _ => Err(ResolveError::InvalidExpression {
                expression: token.to_owned(),
                detail: "expected rfc1123 or iso8601".to_owned(),
            }),
        }
    }
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// Names and short descriptions of every supported system variable.
///
/// This list mirrors the match arms in [`resolve_system`]; editors use it for
/// completion without invoking a [`SystemProvider`] (and therefore without
/// reading any secret values).
pub const SYSTEM_VARIABLES: &[(&str, &str)] = &[
    ("$guid", "random GUID"),
    ("$randomInt", "random integer; takes min and max"),
    ("$timestamp", "Unix timestamp; optional offset in seconds"),
    ("$datetime", "UTC datetime; requires rfc1123 or iso8601"),
    (
        "$localDatetime",
        "local datetime; requires rfc1123 or iso8601",
    ),
    ("$processEnv", "process environment variable; takes a name"),
    ("$dotenv", "dotenv variable; takes a name"),
];

/// Returns true when an expression names a system variable.
#[must_use]
pub fn is_system_expression(expression: &str) -> bool {
    expression.starts_with('$')
}

/// Resolves a system-variable expression.
///
/// # Errors
///
/// Returns [`ResolveError::InvalidExpression`] for malformed expressions,
/// [`ResolveError::Unresolved`] when an environment variable is absent and
/// [`ResolveError::Unknown`] for an unsupported `$name`.
pub fn resolve_system(
    expression: &str,
    provider: &dyn SystemProvider,
) -> Result<ResolvedValue, ResolveError> {
    let mut tokens = expression.split_whitespace();
    let name = tokens.next().unwrap_or_default();
    let rest: Vec<&str> = tokens.collect();

    match name {
        "$guid" if rest.is_empty() => Ok(ResolvedValue::public(guid(provider))),
        "$randomInt" if rest.len() == 2 => {
            let min = parse_i64(rest[0], expression)?;
            let max = parse_i64(rest[1], expression)?;
            if min > max {
                return Err(ResolveError::InvalidExpression {
                    expression: expression.to_owned(),
                    detail: "min must not exceed max".to_owned(),
                });
            }
            let span = i128::from(max) - i128::from(min) + 1;
            let offset = i128::from(provider.random_u64()) % span;
            let result = i64::try_from(i128::from(min) + offset).unwrap_or(min);
            Ok(ResolvedValue::public(result.to_string()))
        }
        "$timestamp" if rest.len() <= 1 => {
            let offset = match rest.first() {
                Some(token) => parse_i64(token, expression)?,
                None => 0,
            };
            let value = provider.unix_timestamp().saturating_add(offset);
            Ok(ResolvedValue::public(value.to_string()))
        }
        "$datetime" | "$localDatetime" if (1..=2).contains(&rest.len()) => {
            let format = DateTimeFormat::parse(rest[0])?;
            let offset = match rest.get(1) {
                Some(token) => parse_i64(token, expression)?,
                None => 0,
            };
            let local_offset = if name == "$localDatetime" {
                i64::from(provider.local_offset_seconds())
            } else {
                0
            };
            let seconds = provider
                .unix_timestamp()
                .saturating_add(offset)
                .saturating_add(local_offset);
            Ok(ResolvedValue::public(format_epoch(
                seconds,
                format,
                local_offset,
            )))
        }
        "$processEnv" | "$dotenv" if rest.len() == 1 => {
            let variable = rest[0];
            let value = if name == "$processEnv" {
                provider.process_env(variable)
            } else {
                provider.dotenv(variable)
            };
            match value {
                Some(value) => Ok(ResolvedValue::new(value, Sensitivity::Secret)),
                None => Err(ResolveError::Unresolved {
                    name: variable.to_owned(),
                }),
            }
        }
        _ => Err(ResolveError::Unknown {
            name: expression.to_owned(),
        }),
    }
}

fn parse_i64(token: &str, expression: &str) -> Result<i64, ResolveError> {
    token
        .parse::<i64>()
        .map_err(|_| ResolveError::InvalidExpression {
            expression: expression.to_owned(),
            detail: format!("expected an integer, got '{token}'"),
        })
}

fn guid(provider: &dyn SystemProvider) -> String {
    use std::fmt::Write;

    let mut bytes = [0_u8; 16];
    bytes[..8].copy_from_slice(&provider.random_u64().to_be_bytes());
    bytes[8..].copy_from_slice(&provider.random_u64().to_be_bytes());
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;

    let mut result = String::with_capacity(36);
    for (index, byte) in bytes.iter().enumerate() {
        if matches!(index, 4 | 6 | 8 | 10) {
            result.push('-');
        }
        let _ = write!(result, "{byte:02x}");
    }
    result
}

fn format_epoch(seconds: i64, format: DateTimeFormat, offset_seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let time_of_day = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = time_of_day / 3_600;
    let minute = (time_of_day % 3_600) / 60;
    let second = time_of_day % 60;
    let weekday_index = usize::try_from((days + 4).rem_euclid(7)).unwrap_or(0);

    match format {
        DateTimeFormat::Rfc1123 => {
            let zone = if offset_seconds == 0 {
                "GMT".to_owned()
            } else {
                let sign = if offset_seconds < 0 { '-' } else { '+' };
                let absolute = offset_seconds.abs();
                format!(
                    "{sign}{:02}{:02}",
                    absolute / 3_600,
                    (absolute % 3_600) / 60
                )
            };
            format!(
                "{}, {:02} {} {:04} {:02}:{:02}:{:02} {zone}",
                WEEKDAYS[weekday_index],
                day,
                MONTHS[month - 1],
                year,
                hour,
                minute,
                second
            )
        }
        DateTimeFormat::Iso8601 => {
            let sign = if offset_seconds < 0 { '-' } else { '+' };
            let absolute = offset_seconds.abs();
            format!(
                "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{sign}{:02}:{:02}",
                year,
                month,
                day,
                hour,
                minute,
                second,
                absolute / 3_600,
                (absolute % 3_600) / 60
            )
        }
    }
}

/// Converts days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, usize, usize) {
    let shifted = days + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    (
        year,
        usize::try_from(month).unwrap_or(1),
        usize::try_from(day).unwrap_or(1),
    )
}

#[cfg(test)]
#[allow(clippy::expect_used)] // tests fail loudly when a fixed provider cannot resolve
mod tests {
    use super::{
        civil_from_days, format_epoch, is_system_expression, resolve_system, DateTimeFormat,
        SystemProvider,
    };
    use crate::{ResolveError, Sensitivity};

    struct FixedProvider;

    impl SystemProvider for FixedProvider {
        fn unix_timestamp(&self) -> i64 {
            0
        }
        fn local_offset_seconds(&self) -> i32 {
            3_600
        }
        fn random_u64(&self) -> u64 {
            0x0123_4567_89ab_cdef
        }
        fn process_env(&self, name: &str) -> Option<String> {
            (name == "HOME").then(|| "/home/test".to_owned())
        }
        fn dotenv(&self, name: &str) -> Option<String> {
            (name == "DOTENV_KEY").then(|| "dotenv-value".to_owned())
        }
    }

    #[test]
    fn recognizes_system_expressions() {
        assert!(is_system_expression("$guid"));
        assert!(!is_system_expression("host"));
    }

    #[test]
    fn guid_has_uuid_v4_layout() {
        let value = resolve_system("$guid", &FixedProvider).expect("guid");
        let guid = value.text();
        assert_eq!(guid.len(), 36);
        assert_eq!(&guid[14..15], "4");
        assert!(matches!(&guid[19..20], "8" | "9" | "a" | "b"));
    }

    #[test]
    fn random_int_respects_bounds() {
        let value = resolve_system("$randomInt 10 19", &FixedProvider).expect("random");
        let number: i64 = value.text().parse().expect("integer");
        assert!((10..=19).contains(&number));
        assert_eq!(
            resolve_system("$randomInt 5 1", &FixedProvider),
            Err(ResolveError::InvalidExpression {
                expression: "$randomInt 5 1".to_owned(),
                detail: "min must not exceed max".to_owned()
            })
        );
    }

    #[test]
    fn completion_names_cover_every_system_variable() {
        for (name, description) in super::SYSTEM_VARIABLES {
            assert!(name.starts_with('$'), "system variable name: {name}");
            assert!(!description.is_empty(), "missing description for {name}");
            assert!(super::is_system_expression(name));
        }
        assert_eq!(super::SYSTEM_VARIABLES.len(), 7);
        assert_eq!(
            resolve_system("$guid", &FixedProvider)
                .expect("guid")
                .text()
                .len(),
            36
        );
    }

    #[test]
    fn timestamp_supports_offsets() {
        assert_eq!(
            resolve_system("$timestamp 60", &FixedProvider)
                .expect("timestamp")
                .text(),
            "60"
        );
    }

    #[test]
    fn datetime_formats_utc_and_local_time() {
        assert_eq!(
            resolve_system("$datetime rfc1123", &FixedProvider)
                .expect("rfc1123")
                .text(),
            "Thu, 01 Jan 1970 00:00:00 GMT"
        );
        assert_eq!(
            resolve_system("$datetime iso8601", &FixedProvider)
                .expect("iso8601")
                .text(),
            "1970-01-01T00:00:00+00:00"
        );
        assert_eq!(
            resolve_system("$localDatetime iso8601", &FixedProvider)
                .expect("local")
                .text(),
            "1970-01-01T01:00:00+01:00"
        );
    }

    #[test]
    fn civil_date_conversion_handles_leap_years() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(31), (1970, 2, 1));
        assert_eq!(civil_from_days(365), (1971, 1, 1));
        assert_eq!(civil_from_days(17_716), (2018, 7, 4));
    }

    #[test]
    fn environment_variables_are_secret() {
        let home = resolve_system("$processEnv HOME", &FixedProvider).expect("HOME");
        assert_eq!(home.text(), "/home/test");
        assert_eq!(home.sensitivity(), Sensitivity::Secret);
        assert_eq!(home.masked(), crate::MASK);

        let key = resolve_system("$dotenv DOTENV_KEY", &FixedProvider).expect("dotenv");
        assert_eq!(key.text(), "dotenv-value");
        assert_eq!(key.sensitivity(), Sensitivity::Secret);
    }

    #[test]
    fn missing_and_unknown_variables_are_errors() {
        assert!(matches!(
            resolve_system("$processEnv MISSING", &FixedProvider),
            Err(ResolveError::Unresolved { .. })
        ));
        assert!(matches!(
            resolve_system("$nope", &FixedProvider),
            Err(ResolveError::Unknown { .. })
        ));
        assert!(matches!(
            resolve_system("$datetime bad", &FixedProvider),
            Err(ResolveError::InvalidExpression { .. })
        ));
    }

    #[test]
    fn rfc1123_uses_numeric_zone_for_local_offsets() {
        assert_eq!(
            format_epoch(3_600, DateTimeFormat::Rfc1123, 3_600),
            "Thu, 01 Jan 1970 01:00:00 +0100"
        );
    }
}
