//! Typed errors produced by the variable resolver.
//!
//! Every failure is a value; no resolver function panics on user input. These
//! errors also carry the data an LSP diagnostic needs to point at a variable.

use thiserror::Error;

/// A failure while resolving a variable expression.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ResolveError {
    /// The named variable has no definition in the active scopes.
    #[error("unresolved variable '{name}'")]
    Unresolved {
        /// Variable name as written in the template.
        name: String,
    },

    /// The definition chain contains a cycle.
    #[error("cyclic variable reference: {cycle}")]
    Cycle {
        /// Human-readable chain, for example `a -> b -> a`.
        cycle: String,
    },

    /// A request-variable path refers to a request that has not been run.
    #[error("request '{name}' has not been executed")]
    NotYetExecuted {
        /// Name from `# @name` or the request line.
        name: String,
    },

    /// The expression names a variable kind the resolver does not know.
    #[error("unknown variable '{name}'")]
    Unknown {
        /// Variable expression as written in the template.
        name: String,
    },

    /// No environment with this name has been loaded.
    #[error("unknown environment '{name}'")]
    UnknownEnvironment {
        /// Environment name from settings, a `# @env` directive or the CLI.
        name: String,
    },

    /// The expression syntax is malformed.
    #[error("invalid variable expression '{expression}': {detail}")]
    InvalidExpression {
        /// Original expression.
        expression: String,
        /// Why it is invalid.
        detail: String,
    },

    /// Variable resolution nested too deeply to be safe.
    #[error("variable resolution exceeded {limit} levels")]
    RecursionLimit {
        /// Maximum number of nested variable references.
        limit: usize,
    },

    /// A `JSONPath` or `XPath` expression is malformed.
    #[error("invalid {kind} path '{path}': {detail}")]
    InvalidPath {
        /// Either `JSONPath` or `XPath`.
        kind: &'static str,
        /// Original path.
        path: String,
        /// Why it is invalid.
        detail: String,
    },
}

#[cfg(test)]
mod tests {
    use super::ResolveError;

    #[test]
    fn errors_have_stable_messages() {
        assert_eq!(
            ResolveError::Unresolved {
                name: "host".into()
            }
            .to_string(),
            "unresolved variable 'host'"
        );
        assert_eq!(
            ResolveError::NotYetExecuted {
                name: "login".into()
            }
            .to_string(),
            "request 'login' has not been executed"
        );
        assert_eq!(
            ResolveError::Cycle {
                cycle: "a -> b -> a".into()
            }
            .to_string(),
            "cyclic variable reference: a -> b -> a"
        );
    }

    #[test]
    fn errors_are_comparable_values() {
        let first = ResolveError::Unknown {
            name: "$nope".into(),
        };
        let second = first.clone();
        assert_eq!(first, second);
    }
}
