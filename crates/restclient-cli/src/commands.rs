//! Implementations of the four CLI commands.
//!
//! All command functions return an [`ExitCode`] rather than exiting the
//! process, so `main` owns process termination and tests can call them
//! directly. Unexpected failures are returned as typed [`CliError`]s.

use std::{
    collections::BTreeMap,
    fs,
    io::{self, IsTerminal, Read, Write},
    path::{Path, PathBuf},
};

use restclient_core::{ResolveError, ResolvedValue, Resolver, UnresolvedPolicy};
use restclient_http::{
    format_response_with_name, to_curl, PrepareError, RequestPreparer, ReqwestTransport, SendError,
    SendOptions, Transport,
};
use restclient_syntax::{
    parse_document_with_diagnostics, Diagnostic, Document, LineIndex, RequestBlock, Severity,
};
use thiserror::Error;
use tokio_util::sync::CancellationToken;

use crate::{
    cli::{CheckArgs, CurlArgs, EnvsArgs, SendArgs},
    runtime::CliSystemProvider,
    settings::{self, SettingsError},
    ExitCode,
};

/// A failure while running a CLI command.
#[derive(Debug, Error)]
#[non_exhaustive]
pub(crate) enum CliError {
    /// Reading a configuration or request file failed.
    #[error("{0}")]
    Settings(#[from] SettingsError),

    /// A request or settings file could not be read.
    #[error("could not read '{path}': {message}")]
    ReadFile {
        /// Path that failed.
        path: PathBuf,
        /// Underlying I/O message.
        message: String,
    },

    /// Output could not be written.
    #[error("could not write '{path}': {message}")]
    WriteFile {
        /// Output path, or `<stdout>`.
        path: PathBuf,
        /// Underlying I/O message.
        message: String,
    },

    /// The current working directory was unavailable.
    #[error("could not determine the current directory: {0}")]
    CurrentDir(String),

    /// Standard input could not be read for prompt values.
    #[error("could not read prompt values from stdin: {0}")]
    PromptInput(String),

    /// No request selector was supplied.
    #[error("select a request with --line, --name or --all")]
    MissingSelection,

    /// `--line` used a value below Zed's 1-based row numbering.
    #[error("invalid --line {line}: line numbers start at 1")]
    InvalidLine {
        /// Value supplied by the caller.
        line: u32,
    },

    /// The file contains no requests.
    #[error("no requests found in '{path}'")]
    NoRequests {
        /// Request file.
        path: PathBuf,
    },

    /// No request covers the selected line.
    #[error("no request found at line {line} in '{path}'")]
    NoRequestAtLine {
        /// 1-based line supplied by the caller.
        line: u32,
        /// Request file.
        path: PathBuf,
    },

    /// No request has the requested `# @name`.
    #[error("request '{name}' not found in '{path}'")]
    UnknownName {
        /// Name supplied by the caller.
        name: String,
        /// Request file.
        path: PathBuf,
    },

    /// The chosen environment does not exist.
    #[error("{0}")]
    Environment(#[from] ResolveError),

    /// A selected request could not be prepared.
    #[error("request {index}: {error}")]
    Prepare {
        /// 1-based position of the request within the selection.
        index: usize,
        /// Typed preparation error.
        error: PrepareError,
    },

    /// The transport failed.
    #[error("send failed: {0}")]
    Send(#[from] SendError),
}

/// Sends the selected request(s) and returns the appropriate exit code.
///
/// # Errors
///
/// Returns [`CliError`] for unreadable files, invalid selections, unresolved
/// variables, preparation failures and transport errors.
pub(crate) async fn run_send(args: &SendArgs) -> Result<ExitCode, CliError> {
    let file = absolute_path(&args.file)?;
    let source = read_source(&file)?;
    let parsed = parse_document_with_diagnostics(&source);
    if report_diagnostics(&source, &parsed.diagnostics) {
        return Ok(ExitCode::Diagnostics);
    }

    let loaded = settings::load(
        &settings::find_workspace_root(&file),
        args.settings.as_deref(),
    )?;
    let prompts = prompt_values(args)?;
    let preparer = make_preparer(
        &file,
        &loaded,
        &parsed,
        args.environment.as_deref(),
        &prompts,
    )?;
    let blocks = select_requests(
        &parsed.document,
        &source,
        args.line,
        args.name.as_deref(),
        args.all,
        &file,
    )?;

    let transport = ReqwestTransport::new();
    let mut saw_http_error = false;
    for (index, block) in blocks.iter().enumerate() {
        let ready = preparer.prepare(block).map_err(|error| CliError::Prepare {
            index: index + 1,
            error,
        })?;
        let response = transport
            .send(&ready.request, &ready.options, CancellationToken::new())
            .await?;
        let bytes =
            format_response_with_name(&response, args.format, ready.request.name.as_deref());
        write_output(
            args.output.as_deref(),
            &bytes,
            blocks.len(),
            index,
            ready.request.name.as_deref(),
        )?;
        if args.fail_on_http_error && (400..600).contains(&response.status) {
            saw_http_error = true;
        }
    }

    Ok(if saw_http_error {
        ExitCode::Http
    } else {
        ExitCode::Ok
    })
}

/// Prints the selected request as a deterministic cURL command.
///
/// # Errors
///
/// Returns [`CliError`] for unreadable files, invalid selections and
/// preparation failures.
pub(crate) fn run_curl(args: &CurlArgs) -> Result<ExitCode, CliError> {
    let file = absolute_path(&args.file)?;
    let source = read_source(&file)?;
    let parsed = parse_document_with_diagnostics(&source);
    let blocks = select_requests(
        &parsed.document,
        &source,
        Some(args.line),
        None,
        false,
        &file,
    )?;
    let loaded = settings::load(
        &settings::find_workspace_root(&file),
        args.settings.as_deref(),
    )?;
    let preparer = make_preparer(
        &file,
        &loaded,
        &parsed,
        args.environment.as_deref(),
        &BTreeMap::new(),
    )?;
    let block = blocks
        .first()
        .ok_or_else(|| CliError::NoRequests { path: file.clone() })?;
    let request = preparer
        .prepare_request(block)
        .map_err(|error| CliError::Prepare { index: 1, error })?;
    println!("{}", to_curl(&request));
    Ok(ExitCode::Ok)
}

/// Parses a file and reports syntax diagnostics for CI use.
///
/// # Errors
///
/// Returns [`CliError`] when the file cannot be read.
pub(crate) fn run_check(args: &CheckArgs) -> Result<ExitCode, CliError> {
    let file = absolute_path(&args.file)?;
    let source = read_source(&file)?;
    let parsed = parse_document_with_diagnostics(&source);
    if report_diagnostics(&source, &parsed.diagnostics) {
        eprintln!("{}: diagnostics found", file.display());
        return Ok(ExitCode::Diagnostics);
    }
    println!("{}: no diagnostics", file.display());
    Ok(ExitCode::Ok)
}

/// Lists the environments discovered for a workspace.
///
/// # Errors
///
/// Returns [`CliError`] for invalid paths or malformed configuration files.
pub(crate) fn run_envs(args: &EnvsArgs) -> Result<ExitCode, CliError> {
    let workspace = match args.workspace.as_deref() {
        Some(path) => absolute_path(path)?,
        None => std::env::current_dir().map_err(|error| CliError::CurrentDir(error.to_string()))?,
    };
    let root = settings::find_workspace_root(&workspace);
    let mut loaded = settings::load(&root, args.settings.as_deref())?;
    settings::activate(&mut loaded.environments, &loaded.settings, None)?;
    let active = loaded
        .environments
        .active()
        .map(restclient_core::Environment::name);
    let names: Vec<&str> = loaded
        .environments
        .environments()
        .map(restclient_core::Environment::name)
        .collect();
    if names.is_empty() {
        println!("(none)");
    } else {
        for name in names {
            if active == Some(name) {
                println!("{name} (active)");
            } else {
                println!("{name}");
            }
        }
    }
    Ok(ExitCode::Ok)
}

/// Selects requests by `--line`, `--name` or `--all`.
///
/// `--line` is 1-based so Zed's `$ZED_ROW` can be passed through unchanged.
/// Selections are returned in document order.
///
/// # Errors
///
/// Returns [`CliError`] when nothing matches or the selector is invalid.
pub(crate) fn select_requests<'a>(
    document: &'a Document,
    source: &str,
    line: Option<u32>,
    name: Option<&str>,
    all: bool,
    path: &Path,
) -> Result<Vec<&'a RequestBlock>, CliError> {
    let requests: Vec<&RequestBlock> = document.requests().collect();
    if requests.is_empty() {
        return Err(CliError::NoRequests {
            path: path.to_path_buf(),
        });
    }
    if all {
        return Ok(requests);
    }
    if let Some(name) = name {
        let matches: Vec<&RequestBlock> = requests
            .into_iter()
            .filter(|block| {
                block
                    .name
                    .as_ref()
                    .is_some_and(|spanned| spanned.value == name)
            })
            .collect();
        if matches.is_empty() {
            return Err(CliError::UnknownName {
                name: name.to_owned(),
                path: path.to_path_buf(),
            });
        }
        return Ok(matches);
    }
    let line = line.ok_or(CliError::MissingSelection)?;
    if line == 0 {
        return Err(CliError::InvalidLine { line });
    }
    let zero_based = line - 1;
    let index = LineIndex::new(source);
    let row =
        index
            .line_byte_range(source, zero_based)
            .ok_or_else(|| CliError::NoRequestAtLine {
                line,
                path: path.to_path_buf(),
            })?;
    let offset = row.start;
    let found = requests
        .iter()
        .copied()
        .find(|block| offset >= block.span.start && offset < block.span.end)
        .or_else(|| {
            requests
                .last()
                .copied()
                .filter(|block| offset == block.span.end)
        });
    found
        .map(|block| vec![block])
        .ok_or_else(|| CliError::NoRequestAtLine {
            line,
            path: path.to_path_buf(),
        })
}

fn prompt_values(args: &SendArgs) -> Result<BTreeMap<String, ResolvedValue>, CliError> {
    let mut values = BTreeMap::new();
    if !io::stdin().is_terminal() {
        let mut text = String::new();
        io::stdin()
            .read_to_string(&mut text)
            .map_err(|error| CliError::PromptInput(error.to_string()))?;
        for (name, value) in parse_prompt_stdin(&text)? {
            values.insert(name, ResolvedValue::secret(value));
        }
    }
    for (name, value) in &args.prompt {
        values.insert(name.clone(), ResolvedValue::secret(value.clone()));
    }
    for (name, value) in &args.public_prompt {
        values.insert(name.clone(), ResolvedValue::public(value.clone()));
    }
    Ok(values)
}

fn parse_prompt_stdin(text: &str) -> Result<Vec<(String, String)>, CliError> {
    let mut values = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((name, value)) = trimmed.split_once('=') else {
            return Err(CliError::PromptInput(format!(
                "line {} is not NAME=VALUE",
                index + 1
            )));
        };
        let name = name.trim();
        if name.is_empty() {
            return Err(CliError::PromptInput(format!(
                "line {} has an empty name",
                index + 1
            )));
        }
        values.push((name.to_owned(), value.trim().to_owned()));
    }
    Ok(values)
}

fn make_preparer(
    file: &Path,
    loaded: &settings::LoadedSettings,
    parsed: &restclient_syntax::ParseResult,
    environment: Option<&str>,
    prompts: &BTreeMap<String, ResolvedValue>,
) -> Result<RequestPreparer, CliError> {
    let mut environments = loaded.environments.clone();
    settings::activate(&mut environments, &loaded.settings, environment)?;
    let policy = if loaded.settings.unresolved_variables.as_deref() == Some("warn") {
        UnresolvedPolicy::Warn
    } else {
        UnresolvedPolicy::Error
    };
    let mut resolver = Resolver::from_document(&parsed.document, environments)
        .with_system_provider(CliSystemProvider::new(loaded.dotenv.clone()))
        .with_unresolved_policy(policy);
    for (name, value) in prompts {
        resolver.insert_prompt(name.clone(), value.clone());
    }
    let mut options = SendOptions::default();
    for (name, value) in &loaded.settings.default_headers {
        options = options.with_default_header(name, value);
    }
    if let Some(limit) = loaded.settings.max_body_bytes {
        options = options.with_max_body_bytes(limit);
    }
    Ok(RequestPreparer::new(settings::find_workspace_root(file), resolver).with_options(options))
}

fn read_source(path: &Path) -> Result<String, CliError> {
    fs::read_to_string(path).map_err(|error| CliError::ReadFile {
        path: path.to_path_buf(),
        message: error.to_string(),
    })
}

fn absolute_path(path: &Path) -> Result<PathBuf, CliError> {
    if path.is_absolute() {
        return Ok(path.to_path_buf());
    }
    let current =
        std::env::current_dir().map_err(|error| CliError::CurrentDir(error.to_string()))?;
    Ok(current.join(path))
}

fn report_diagnostics(source: &str, diagnostics: &[Diagnostic]) -> bool {
    let index = LineIndex::new(source);
    let mut has_error = false;
    for diagnostic in diagnostics {
        let position = index.byte_to_position(source, diagnostic.span.start);
        let severity = match diagnostic.severity {
            Severity::Error => {
                has_error = true;
                "error"
            }
            Severity::Warning => "warning",
            Severity::Hint => "hint",
            _ => "note",
        };
        eprintln!(
            "{}:{}: {}: {:?}: {}",
            position.line + 1,
            position.character + 1,
            severity,
            diagnostic.code,
            diagnostic.message
        );
    }
    has_error
}

fn write_output(
    output: Option<&Path>,
    bytes: &[u8],
    total: usize,
    index: usize,
    name: Option<&str>,
) -> Result<(), CliError> {
    match output {
        None => std::io::stdout()
            .write_all(bytes)
            .map_err(|error| CliError::WriteFile {
                path: PathBuf::from("<stdout>"),
                message: error.to_string(),
            }),
        Some(path) if total == 1 => fs::write(path, bytes).map_err(|error| CliError::WriteFile {
            path: path.to_path_buf(),
            message: error.to_string(),
        }),
        Some(directory) => {
            fs::create_dir_all(directory).map_err(|error| CliError::WriteFile {
                path: directory.to_path_buf(),
                message: error.to_string(),
            })?;
            let filename = format!(
                "{:02}-{}.httpresp",
                index + 1,
                sanitize(name.unwrap_or("request"))
            );
            fs::write(directory.join(&filename), bytes).map_err(|error| CliError::WriteFile {
                path: directory.join(&filename),
                message: error.to_string(),
            })
        }
    }
}

fn sanitize(name: &str) -> String {
    let mut output = String::new();
    for character in name.chars().take(40) {
        if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
            output.push(character);
        } else if !output.ends_with('-') {
            output.push('-');
        }
    }
    let trimmed = output.trim_matches('-');
    if trimmed.is_empty() {
        "request".to_owned()
    } else {
        trimmed.to_owned()
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)] // fixed fixtures must fail loudly
mod tests {
    use super::{parse_prompt_stdin, sanitize, select_requests, CliError};
    use restclient_syntax::parse_document;

    const SOURCE: &str = "### first\nGET https://example.com/one\n\n### second\n# @name login\nPOST https://example.com/two\n\n### third\nGET https://example.com/three\n";

    #[test]
    fn prompt_stdin_ignores_comments_and_reports_bad_lines_without_values() {
        let parsed = parse_prompt_stdin("# comment\n\ntoken = s3cr3t\nurl=https://example.com\n")
            .expect("valid prompt lines");
        assert_eq!(
            parsed,
            vec![
                ("token".to_owned(), "s3cr3t".to_owned()),
                ("url".to_owned(), "https://example.com".to_owned()),
            ]
        );
        let error = parse_prompt_stdin("=oops\n").expect_err("empty name");
        let message = error.to_string();
        assert!(!message.contains("oops"), "error: {message}");
        assert!(parse_prompt_stdin("broken\n").is_err());
    }

    #[test]
    fn line_selection_accepts_zed_rows() {
        let document = parse_document(SOURCE);
        let path = std::path::Path::new("demo.http");
        let one = select_requests(&document, SOURCE, Some(1), None, false, path).expect("line 1");
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].name, None);

        let two = select_requests(&document, SOURCE, Some(5), None, false, path).expect("line 5");
        assert_eq!(
            two[0].name.as_ref().map(|name| name.value.as_str()),
            Some("login")
        );

        let three = select_requests(&document, SOURCE, Some(9), None, false, path).expect("line 9");
        assert_eq!(three.len(), 1);
    }

    #[test]
    fn name_and_all_selection_work() {
        let document = parse_document(SOURCE);
        let path = std::path::Path::new("demo.http");
        let by_name =
            select_requests(&document, SOURCE, None, Some("login"), false, path).expect("name");
        assert_eq!(by_name.len(), 1);
        assert_eq!(
            by_name[0].name.as_ref().map(|name| name.value.as_str()),
            Some("login")
        );
        let all = select_requests(&document, SOURCE, None, None, true, path).expect("all");
        assert_eq!(all.len(), 3);
    }

    #[test]
    fn invalid_selections_return_typed_errors() {
        let document = parse_document(SOURCE);
        let path = std::path::Path::new("demo.http");
        assert!(matches!(
            select_requests(&document, SOURCE, None, None, false, path),
            Err(CliError::MissingSelection)
        ));
        assert!(matches!(
            select_requests(&document, SOURCE, Some(0), None, false, path),
            Err(CliError::InvalidLine { line: 0 })
        ));
        assert!(matches!(
            select_requests(&document, SOURCE, Some(500), None, false, path),
            Err(CliError::NoRequestAtLine { .. })
        ));
        assert!(matches!(
            select_requests(&document, SOURCE, None, Some("missing"), false, path),
            Err(CliError::UnknownName { .. })
        ));
    }

    #[test]
    fn output_names_are_safe() {
        assert_eq!(sanitize("login request/1"), "login-request-1");
        assert_eq!(sanitize("///"), "request");
        assert_eq!(sanitize("a".repeat(100).as_str()).len(), 40);
    }
}
