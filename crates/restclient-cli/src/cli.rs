//! Command line argument definitions and documented exit codes.
//!
//! The CLI mirrors Zed's task variables: `--line` accepts Zed's 1-based
//! `$ZED_ROW` directly so `.zed/tasks.json` needs no arithmetic.

use std::{fmt, path::PathBuf};

use clap::{Args, Parser, Subcommand};
use restclient_http::ResponseFormat;

/// Process exit statuses returned by `restclient`.
///
/// Clap itself exits with `2` for usage errors; the other values are chosen by
/// this CLI and documented in `docs/SETTINGS.md` §8.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub(crate) enum ExitCode {
    /// The command completed successfully.
    Ok,
    /// A runtime, I/O, selection or preparation error occurred.
    Error,
    /// Invalid command line arguments (clap's own status).
    Usage,
    /// `check` found one or more error-severity diagnostics.
    Diagnostics,
    /// `--fail-on-http-error` saw a 4xx/5xx response.
    Http,
}

impl ExitCode {
    /// Returns the numeric process status.
    #[must_use]
    pub(crate) const fn code(self) -> i32 {
        match self {
            Self::Ok => 0,
            Self::Error => 1,
            Self::Usage => 2,
            Self::Diagnostics => 3,
            Self::Http => 4,
        }
    }
}

/// Top-level command line parser.
#[derive(Debug, Parser)]
#[command(name = "restclient", version, about = "REST Client for Zed")]
#[command(subcommand_required = true, arg_required_else_help = true)]
pub(crate) struct Cli {
    /// Command to run.
    #[command(subcommand)]
    pub command: Command,
}

/// Available CLI commands.
#[derive(Debug, Subcommand)]
#[non_exhaustive]
pub(crate) enum Command {
    /// Send one or more requests from a `.http` file.
    Send(SendArgs),
    /// Print a prepared request as a cURL command.
    Curl(CurlArgs),
    /// Parse a `.http` file and report diagnostics for CI.
    Check(CheckArgs),
    /// List the environments discovered in settings and env files.
    Envs(EnvsArgs),
}

/// Options for `restclient send`.
#[derive(Args)]
#[non_exhaustive]
pub(crate) struct SendArgs {
    /// `.http` file containing the request(s).
    pub file: PathBuf,

    /// 1-based line number, matching Zed's `$ZED_ROW`.
    #[arg(long, value_name = "N", conflicts_with_all = ["name", "all"])]
    pub line: Option<u32>,

    /// Send the request with this `# @name`.
    #[arg(long, value_name = "NAME", conflicts_with_all = ["line", "all"])]
    pub name: Option<String>,

    /// Send every request in the file.
    #[arg(long, conflicts_with_all = ["line", "name"])]
    pub all: bool,

    /// Activate the named environment.
    #[arg(long = "env", value_name = "NAME")]
    pub environment: Option<String>,

    /// Supply a `# @prompt` variable as a secret value (repeatable).
    #[arg(long, value_name = "NAME=VALUE", value_parser = parse_prompt_pair)]
    pub prompt: Vec<(String, String)>,

    /// Supply a `# @prompt` variable as a non-secret value (repeatable).
    #[arg(long, value_name = "NAME=VALUE", value_parser = parse_prompt_pair)]
    pub public_prompt: Vec<(String, String)>,

    /// Response presentation format.
    #[arg(long, default_value = "pretty", value_name = "FORMAT")]
    pub format: ResponseFormat,

    /// Write output here instead of stdout (a directory with `--all`).
    #[arg(long, value_name = "PATH")]
    pub output: Option<PathBuf>,

    /// Disable ANSI colours. CLI output is plain text, so this is accepted
    /// for parity with editor tasks and future coloured presenters.
    #[arg(long)]
    pub no_color: bool,

    /// Exit with status 4 when any response has a 4xx/5xx status.
    #[arg(long)]
    pub fail_on_http_error: bool,

    /// Explicit path to a Zed `settings.json`.
    #[arg(long, value_name = "PATH")]
    pub settings: Option<PathBuf>,
}

impl fmt::Debug for SendArgs {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SendArgs")
            .field("file", &self.file)
            .field("line", &self.line)
            .field("name", &self.name)
            .field("all", &self.all)
            .field("environment", &self.environment)
            .field("prompt", &MaskedPromptPairs(&self.prompt))
            .field("public_prompt", &MaskedPromptPairs(&self.public_prompt))
            .field("format", &self.format)
            .field("output", &self.output)
            .field("no_color", &self.no_color)
            .field("fail_on_http_error", &self.fail_on_http_error)
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}

struct MaskedPromptPairs<'a>(&'a [(String, String)]);

impl fmt::Debug for MaskedPromptPairs<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut map = formatter.debug_map();
        for (name, _) in self.0 {
            map.entry(name, &"***");
        }
        map.finish()
    }
}

fn parse_prompt_pair(value: &str) -> Result<(String, String), String> {
    let Some((name, text)) = value.split_once('=') else {
        return Err("expected NAME=VALUE".to_owned());
    };
    let name = name.trim();
    if name.is_empty() {
        return Err("prompt name must not be empty".to_owned());
    }
    Ok((name.to_owned(), text.to_owned()))
}

/// Options for `restclient curl`.
#[derive(Debug, Args)]
#[non_exhaustive]
pub(crate) struct CurlArgs {
    /// `.http` file containing the request.
    pub file: PathBuf,

    /// 1-based line number, matching Zed's `$ZED_ROW`.
    #[arg(long, value_name = "N", required = true)]
    pub line: u32,

    /// Activate the named environment.
    #[arg(long = "env", value_name = "NAME")]
    pub environment: Option<String>,

    /// Explicit path to a Zed `settings.json`.
    #[arg(long, value_name = "PATH")]
    pub settings: Option<PathBuf>,
}

/// Options for `restclient check`.
#[derive(Debug, Args)]
#[non_exhaustive]
pub(crate) struct CheckArgs {
    /// `.http` file to validate.
    pub file: PathBuf,
}

/// Options for `restclient envs`.
#[derive(Debug, Args)]
#[non_exhaustive]
pub(crate) struct EnvsArgs {
    /// Workspace to search for settings and env files.
    #[arg(long, value_name = "PATH")]
    pub workspace: Option<PathBuf>,

    /// Explicit path to a Zed `settings.json`.
    #[arg(long, value_name = "PATH")]
    pub settings: Option<PathBuf>,
}

/// Parses argv, prepending a stable program name for tests and tests.json.
#[must_use = "parse returns an error that callers must handle"]
pub(crate) fn parse_args(
    argv: impl IntoIterator<Item = impl Into<std::ffi::OsString>>,
) -> Result<Cli, clap::Error> {
    Cli::try_parse_from(
        std::iter::once(std::ffi::OsString::from("restclient"))
            .chain(argv.into_iter().map(Into::into)),
    )
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic)] // fixed argv fixtures must fail loudly
mod tests {
    use super::{parse_args, parse_prompt_pair, Command, ExitCode, ResponseFormat};

    #[test]
    fn send_defaults_to_pretty_and_current_line_unset() {
        let cli = parse_args(["send", "demo.http"]).expect("parse send");
        let Command::Send(args) = cli.command else {
            panic!("expected send command");
        };
        assert_eq!(args.file, std::path::Path::new("demo.http"));
        assert_eq!(args.format, ResponseFormat::Pretty);
        assert!(args.line.is_none());
        assert!(!args.all);
        assert!(!args.no_color);
        assert!(!args.fail_on_http_error);
    }

    #[test]
    fn send_accepts_tasks_json_invocation() {
        let cli = parse_args(["send", "/tmp/demo.http", "--line", "7"]).expect("parse task");
        let Command::Send(args) = cli.command else {
            panic!("expected send command");
        };
        assert_eq!(args.line, Some(7));
    }

    #[test]
    fn send_selection_flags_conflict() {
        assert!(parse_args(["send", "demo.http", "--line", "1", "--all"]).is_err());
        assert!(parse_args(["send", "demo.http", "--name", "login", "--all"]).is_err());
        assert!(parse_args(["send", "demo.http", "--name", "login", "--line", "2"]).is_err());
    }

    #[test]
    fn send_parses_all_flags() {
        let cli = parse_args([
            "send",
            "demo.http",
            "--env",
            "dev",
            "--format",
            "json",
            "--output",
            "out.txt",
            "--no-color",
            "--fail-on-http-error",
            "--settings",
            "settings.json",
        ])
        .expect("parse flags");
        let Command::Send(args) = cli.command else {
            panic!("expected send command");
        };
        assert_eq!(args.environment.as_deref(), Some("dev"));
        assert_eq!(args.format, ResponseFormat::Json);
        assert_eq!(args.output, Some(std::path::PathBuf::from("out.txt")));
        assert!(args.no_color);
        assert!(args.fail_on_http_error);
        assert_eq!(
            args.settings,
            Some(std::path::PathBuf::from("settings.json"))
        );
    }

    #[test]
    fn prompt_flags_are_repeatable_and_masked_in_debug() {
        let cli = parse_args([
            "send",
            "demo.http",
            "--prompt",
            "token=one=two",
            "--public-prompt",
            "host=https://example.com",
        ])
        .expect("parse prompts");
        let Command::Send(args) = cli.command else {
            panic!("expected send command");
        };
        assert_eq!(args.prompt, [("token".to_owned(), "one=two".to_owned())]);
        assert_eq!(
            args.public_prompt,
            [("host".to_owned(), "https://example.com".to_owned())]
        );
        let debug = format!("{args:?}");
        assert!(!debug.contains("one=two"), "debug: {debug}");
        assert!(!debug.contains("https://example.com"), "debug: {debug}");
        assert!(parse_prompt_pair("=value").is_err());
        assert!(parse_prompt_pair("name").is_err());
        assert_eq!(
            parse_prompt_pair(" name = value "),
            Ok(("name".to_owned(), " value ".to_owned()))
        );
    }

    #[test]
    fn unknown_format_is_rejected() {
        assert!(parse_args(["send", "demo.http", "--format", "yaml"]).is_err());
    }

    #[test]
    fn curl_requires_line() {
        assert!(parse_args(["curl", "demo.http"]).is_err());
        let cli =
            parse_args(["curl", "demo.http", "--line", "3", "--env", "dev"]).expect("parse curl");
        let Command::Curl(args) = cli.command else {
            panic!("expected curl command");
        };
        assert_eq!(args.line, 3);
        assert_eq!(args.environment.as_deref(), Some("dev"));
    }

    #[test]
    fn check_and_envs_parse() {
        assert!(matches!(
            parse_args(["check", "demo.http"])
                .expect("parse check")
                .command,
            Command::Check(_)
        ));
        let cli = parse_args(["envs", "--workspace", "."]).expect("parse envs");
        let Command::Envs(args) = cli.command else {
            panic!("expected envs command");
        };
        assert_eq!(args.workspace, Some(std::path::PathBuf::from(".")));
    }

    #[test]
    fn exit_codes_are_stable() {
        assert_eq!(ExitCode::Ok.code(), 0);
        assert_eq!(ExitCode::Error.code(), 1);
        assert_eq!(ExitCode::Usage.code(), 2);
        assert_eq!(ExitCode::Diagnostics.code(), 3);
        assert_eq!(ExitCode::Http.code(), 4);
    }
}
