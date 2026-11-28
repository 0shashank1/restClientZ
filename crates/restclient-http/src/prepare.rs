//! Turning a parsed request block into a request ready for a [`Transport`].
//!
//! This module owns the small amount of I/O in the crate: file includes are
//! read through an injectable [`FileReader`] so the security checks (workspace
//! escape and symlink rejection) can be tested without touching the real disk.
//! Variable resolution itself stays in pure `restclient-core`.

use std::{
    fmt, io,
    path::{Component, Path, PathBuf},
    sync::Arc,
};

use base64::Engine;
use percent_encoding::{utf8_percent_encode, AsciiSet, CONTROLS};
use restclient_core::{ResolveError, Resolver};
use restclient_syntax::{
    parse_template, Body, DirectiveKind, Field, Part, RequestBlock, Span, Template, TemplatePart,
};
use thiserror::Error;
use url::Url;

use crate::{digest, PreparedRequest, SendOptions};

/// Characters percent-encoded in form fields. Unreserved characters
/// (`A-Z a-z 0-9 - . _ ~`) stay literal.
const FORM_ENCODE_SET: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'!')
    .add(b'"')
    .add(b'#')
    .add(b'$')
    .add(b'%')
    .add(b'&')
    .add(b'\'')
    .add(b'(')
    .add(b')')
    .add(b'*')
    .add(b'+')
    .add(b',')
    .add(b'/')
    .add(b':')
    .add(b';')
    .add(b'<')
    .add(b'=')
    .add(b'>')
    .add(b'?')
    .add(b'@')
    .add(b'[')
    .add(b'\\')
    .add(b']')
    .add(b'^')
    .add(b'`')
    .add(b'{')
    .add(b'|')
    .add(b'}');

/// A failure while preparing a request.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PrepareError {
    /// A variable could not be resolved. The byte span points at the offending
    /// `{{...}}` reference when one can be identified.
    #[error("variable resolution failed at bytes {start}..{end}: {error}")]
    Resolve {
        /// Start byte of the reference (or of the enclosing value).
        start: usize,
        /// End byte of the reference (or of the enclosing value).
        end: usize,
        /// The underlying typed resolver error.
        #[source]
        error: ResolveError,
    },

    /// The resolved URL is malformed or uses an unsupported scheme.
    #[error("invalid request URL '{url}': {message}")]
    InvalidUrl {
        /// Resolved URL text.
        url: String,
        /// Why it was rejected.
        message: String,
    },

    /// An `Authorization: Basic ...` value was empty.
    #[error("invalid Authorization header: {0}")]
    InvalidAuthorization(String),

    /// A file include resolves outside the workspace root.
    #[error("file include '{path}' escapes the workspace root")]
    WorkspaceEscape {
        /// The path as written in the document.
        path: String,
    },

    /// A file include passes through a symbolic link.
    #[error("file include '{path}' is a symlink")]
    Symlink {
        /// The path as written in the document.
        path: String,
    },

    /// Reading or canonicalizing an include file failed.
    #[error("could not read file include '{path}': {message}")]
    Io {
        /// The path as written in the document.
        path: String,
        /// Underlying diagnostic.
        message: String,
    },

    /// A `<@encoding` value is not supported.
    #[error("unsupported file encoding '{0}'")]
    UnsupportedEncoding(String),

    /// An include that needs variable processing is not valid text.
    #[error("file include '{path}' is not valid {encoding}: {message}")]
    InvalidText {
        /// The path as written in the document.
        path: String,
        /// Declared or default encoding.
        encoding: String,
        /// Underlying diagnostic.
        message: String,
    },

    /// A GraphQL request's body was not a JSON object.
    #[error("GraphQL body must be a JSON object")]
    InvalidGraphQlBody,

    /// A GraphQL request's JSON body was malformed.
    #[error("GraphQL body is not valid JSON: {message}")]
    InvalidGraphQlJson {
        /// Fixed parser diagnostic; never includes the body text.
        message: String,
    },

    /// A GraphQL request omitted or mistyped the `query` field.
    #[error("GraphQL body must contain a non-empty string 'query'")]
    MissingGraphQlQuery,

    /// A GraphQL request supplied a non-object `variables` field.
    #[error("GraphQL 'variables' must be a JSON object")]
    InvalidGraphQlVariables,

    /// A future body kind that this version cannot encode.
    #[error("unsupported body kind")]
    UnsupportedBody,
}

/// Filesystem seam for file includes. The real implementation is
/// [`FsFileReader`]; tests can script failures and symlinks with a fake.
pub trait FileReader: Send + Sync {
    /// Reads the bytes at `path`.
    ///
    /// # Errors
    ///
    /// Returns the underlying I/O error.
    fn read(&self, path: &Path) -> io::Result<Vec<u8>>;

    /// Resolves `path` to an absolute, canonical path.
    ///
    /// # Errors
    ///
    /// Returns the underlying I/O error, including when the path is missing.
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf>;

    /// Reports whether `path` is a symbolic link.
    ///
    /// # Errors
    ///
    /// Returns the underlying I/O error when metadata is unavailable.
    fn is_symlink(&self, path: &Path) -> io::Result<bool>;
}

/// [`FileReader`] backed by the real filesystem.
#[derive(Debug, Clone, Copy, Default)]
pub struct FsFileReader;

impl FileReader for FsFileReader {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        std::fs::read(path)
    }

    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        std::fs::canonicalize(path)
    }

    fn is_symlink(&self, path: &Path) -> io::Result<bool> {
        Ok(std::fs::symlink_metadata(path)?.file_type().is_symlink())
    }
}

/// A prepared request plus the per-request option overrides from directives.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PreparedSend {
    /// The request to hand to a [`Transport`](crate::Transport).
    pub request: PreparedRequest,
    /// Settings with `# @no-redirect` / `# @no-cookie-jar` applied.
    pub options: SendOptions,
}

/// Resolves one request block into a sendable request and its options.
pub struct RequestPreparer {
    workspace_root: PathBuf,
    resolver: Resolver,
    options: SendOptions,
    reader: Arc<dyn FileReader>,
}

impl fmt::Debug for RequestPreparer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RequestPreparer")
            .field("workspace_root", &self.workspace_root)
            .field("resolver", &self.resolver)
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

impl RequestPreparer {
    /// Creates a preparer using the real filesystem for file includes.
    #[must_use]
    pub fn new(workspace_root: impl Into<PathBuf>, resolver: Resolver) -> Self {
        Self::with_reader(workspace_root, resolver, Arc::new(FsFileReader))
    }

    /// Creates a preparer with a custom file reader.
    #[must_use]
    pub fn with_reader(
        workspace_root: impl Into<PathBuf>,
        resolver: Resolver,
        reader: Arc<dyn FileReader>,
    ) -> Self {
        Self {
            workspace_root: workspace_root.into(),
            resolver,
            options: SendOptions::default(),
            reader,
        }
    }

    /// Sets the base options that per-request directives modify.
    #[must_use]
    pub fn with_options(mut self, options: SendOptions) -> Self {
        self.options = options;
        self
    }

    /// Returns the resolver used by this preparer.
    #[must_use]
    pub const fn resolver(&self) -> &Resolver {
        &self.resolver
    }

    /// Prepares a request and applies its directive overrides to the options.
    ///
    /// # Errors
    ///
    /// Returns a typed [`PrepareError`] for unresolved variables, malformed
    /// URLs or authorization headers, and unsafe or unreadable file includes.
    pub fn prepare(&self, block: &RequestBlock) -> Result<PreparedSend, PrepareError> {
        let mut options = self.options.clone();
        for directive in &block.directives {
            match directive.kind {
                DirectiveKind::NoRedirect => options.follow_redirects = false,
                DirectiveKind::NoCookieJar => options.use_cookies = false,
                _ => {}
            }
        }

        let url_text = self.resolve_at(&block.target.value, block.target.span)?;
        let url = Url::parse(url_text.trim()).map_err(|error| PrepareError::InvalidUrl {
            url: url_text.clone(),
            message: error.to_string(),
        })?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(PrepareError::InvalidUrl {
                url: url_text,
                message: format!("unsupported scheme '{}'", url.scheme()),
            });
        }

        let body = block
            .body
            .as_ref()
            .map(|body| self.resolve_body(&body.value, body.span))
            .transpose()?
            .unwrap_or_default();

        let mut request = PreparedRequest::new(block.method.value.name(), url.to_string());
        if let Some(name) = &block.name {
            request = request.with_name(name.value.clone());
        }
        for header in &block.headers {
            let value = self.resolve_at(&header.value.value, header.value.span)?;
            if header.is("authorization") {
                match digest::parse_credentials(&value) {
                    Ok(Some(credentials)) => {
                        request = request.with_digest_auth(credentials);
                        continue;
                    }
                    Ok(None) => {}
                    Err(_) => {
                        return Err(PrepareError::InvalidAuthorization(
                            "invalid Digest credentials".to_owned(),
                        ));
                    }
                }
            }
            let value = if header.is("authorization") {
                basic_auth(&value)?
            } else {
                value
            };
            request = request.with_header(header.name.value.clone(), value);
        }
        let graphql = request
            .header("x-request-type")
            .is_some_and(|value| value.trim().eq_ignore_ascii_case("graphql"));
        if graphql {
            validate_graphql_body(&body)?;
        }
        if !body.is_empty() && request.content_type().is_none() {
            let content_type = if graphql {
                Some("application/json".to_owned())
            } else {
                match block.body.as_ref().map(|body| &body.value) {
                    Some(Body::Form(_)) => Some("application/x-www-form-urlencoded".to_owned()),
                    Some(Body::Multipart { boundary, .. }) => {
                        Some(format!("multipart/form-data; boundary={boundary}"))
                    }
                    _ => None,
                }
            };
            if let Some(content_type) = content_type {
                request = request.with_header("Content-Type", content_type);
            }
        }
        request.body = body;

        Ok(PreparedSend { request, options })
    }

    /// Prepares only the request, using the base options unchanged.
    ///
    /// # Errors
    ///
    /// Propagates the same errors as [`Self::prepare`].
    pub fn prepare_request(&self, block: &RequestBlock) -> Result<PreparedRequest, PrepareError> {
        self.prepare(block).map(|prepared| prepared.request)
    }

    fn resolve_at(&self, template: &Template, fallback: Span) -> Result<String, PrepareError> {
        match self.resolver.resolve_template(template) {
            Ok(value) => Ok(value.text().to_owned()),
            Err(error) => {
                let span = error_span(template, &error).unwrap_or(fallback);
                Err(PrepareError::Resolve {
                    start: span.start,
                    end: span.end,
                    error,
                })
            }
        }
    }

    fn resolve_body(&self, body: &Body, span: Span) -> Result<Vec<u8>, PrepareError> {
        match body {
            Body::Raw(template) => Ok(self.resolve_at(template, span)?.into_bytes()),
            Body::File {
                path,
                process_vars,
                encoding,
            } => {
                let path_text = self.resolve_at(path, span)?;
                let bytes = self.load_file(&path_text)?;
                if !*process_vars {
                    return Ok(bytes);
                }
                let text = decode_text(&bytes, encoding.as_deref(), &path_text)?;
                let template = parse_template(&text, Span::new(0, text.len()));
                Ok(self.resolve_at(&template, span)?.into_bytes())
            }
            Body::Form(fields) => Ok(self.resolve_form(fields)?.into_bytes()),
            Body::Multipart { boundary, parts } => self.resolve_multipart(boundary, parts),
            _ => Err(PrepareError::UnsupportedBody),
        }
    }

    fn resolve_form(&self, fields: &[Field]) -> Result<String, PrepareError> {
        let mut pairs = Vec::with_capacity(fields.len());
        for field in fields {
            let value = self.resolve_at(&field.value, field.span)?;
            pairs.push(format!(
                "{}={}",
                encode_form(&field.name.value),
                encode_form(&value)
            ));
        }
        Ok(pairs.join("&"))
    }

    fn resolve_multipart(&self, boundary: &str, parts: &[Part]) -> Result<Vec<u8>, PrepareError> {
        let mut output = Vec::new();
        for part in parts {
            output.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
            for header in &part.headers {
                let value = self.resolve_at(&header.value.value, header.value.span)?;
                output
                    .extend_from_slice(format!("{}: {}\r\n", header.name.value, value).as_bytes());
            }
            output.extend_from_slice(b"\r\n");
            let part_body = self.resolve_body(&part.body.value, part.body.span)?;
            if matches!(part.body.value, Body::Raw(_)) {
                let mut normalized = crlf(&part_body);
                while normalized.ends_with(b"\r\n") {
                    normalized.truncate(normalized.len() - 2);
                }
                output.extend_from_slice(&normalized);
            } else {
                output.extend_from_slice(&part_body);
            }
            output.extend_from_slice(b"\r\n");
        }
        output.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
        Ok(output)
    }

    fn load_file(&self, path_text: &str) -> Result<Vec<u8>, PrepareError> {
        let path = Path::new(path_text.trim());
        if path.as_os_str().is_empty() {
            return Err(PrepareError::Io {
                path: path_text.to_owned(),
                message: "empty include path".to_owned(),
            });
        }
        let joined = if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.workspace_root.join(path)
        };
        let canonical_root = self
            .reader
            .canonicalize(&self.workspace_root)
            .map_err(|error| prepare_io(path_text, &error))?;
        let canonical_target = self
            .reader
            .canonicalize(&joined)
            .map_err(|error| prepare_io(path_text, &error))?;
        if !canonical_target.starts_with(&canonical_root) {
            return Err(PrepareError::WorkspaceEscape {
                path: path_text.to_owned(),
            });
        }

        let mut cursor = self.workspace_root.clone();
        for component in path.components() {
            match component {
                Component::CurDir => {}
                Component::ParentDir => {
                    cursor.pop();
                }
                Component::Normal(part) => {
                    cursor.push(part);
                    if self
                        .reader
                        .is_symlink(&cursor)
                        .map_err(|error| prepare_io(path_text, &error))?
                    {
                        return Err(PrepareError::Symlink {
                            path: path_text.to_owned(),
                        });
                    }
                }
                Component::RootDir | Component::Prefix(_) => {
                    cursor = PathBuf::from(component.as_os_str());
                }
            }
        }
        self.reader
            .read(&joined)
            .map_err(|error| prepare_io(path_text, &error))
    }
}

fn prepare_io(path: &str, error: &io::Error) -> PrepareError {
    PrepareError::Io {
        path: path.to_owned(),
        message: error.to_string(),
    }
}

fn encode_form(value: &str) -> String {
    utf8_percent_encode(value, FORM_ENCODE_SET).to_string()
}

/// Normalizes raw multipart part text to CRLF, as required by RFC 2046.
fn crlf(bytes: &[u8]) -> Vec<u8> {
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'\r' => {
                output.extend_from_slice(b"\r\n");
                index += usize::from(bytes.get(index + 1) == Some(&b'\n')) + 1;
            }
            b'\n' => {
                output.extend_from_slice(b"\r\n");
                index += 1;
            }
            byte => {
                output.push(byte);
                index += 1;
            }
        }
    }
    output
}

fn decode_text(bytes: &[u8], encoding: Option<&str>, path: &str) -> Result<String, PrepareError> {
    let lowered = encoding.map(str::to_ascii_lowercase);
    match lowered.as_deref() {
        None | Some("utf-8" | "utf8") => {
            String::from_utf8(bytes.to_vec()).map_err(|error| PrepareError::InvalidText {
                path: path.to_owned(),
                encoding: "UTF-8".to_owned(),
                message: error.to_string(),
            })
        }
        Some("latin1" | "iso-8859-1" | "iso8859-1") => {
            Ok(bytes.iter().map(|byte| char::from(*byte)).collect())
        }
        Some(other) => Err(PrepareError::UnsupportedEncoding(other.to_owned())),
    }
}

fn error_span(template: &Template, error: &ResolveError) -> Option<Span> {
    let needle = match error {
        ResolveError::Unresolved { name }
        | ResolveError::Unknown { name }
        | ResolveError::NotYetExecuted { name } => name.as_str(),
        ResolveError::InvalidExpression { expression, .. } => expression.as_str(),
        ResolveError::InvalidPath { path, .. } => path.as_str(),
        _ => return None,
    };
    template.parts.iter().find_map(|part| match part {
        TemplatePart::Variable(variable)
            if variable.expression == needle || variable.expression.contains(needle) =>
        {
            Some(variable.span)
        }
        _ => None,
    })
}

fn validate_graphql_body(body: &[u8]) -> Result<(), PrepareError> {
    let value: serde_json::Value =
        serde_json::from_slice(body).map_err(|error| PrepareError::InvalidGraphQlJson {
            message: error.to_string(),
        })?;
    let object = value.as_object().ok_or(PrepareError::InvalidGraphQlBody)?;
    let query = object
        .get("query")
        .and_then(serde_json::Value::as_str)
        .ok_or(PrepareError::MissingGraphQlQuery)?;
    if query.trim().is_empty() {
        return Err(PrepareError::MissingGraphQlQuery);
    }
    if let Some(variables) = object.get("variables") {
        if !variables.is_null() && !variables.is_object() {
            return Err(PrepareError::InvalidGraphQlVariables);
        }
    }
    Ok(())
}

fn basic_auth(value: &str) -> Result<String, PrepareError> {
    let Some((scheme, credentials)) = value.split_once(' ') else {
        return Ok(value.to_owned());
    };
    if !scheme.eq_ignore_ascii_case("basic") {
        return Ok(value.to_owned());
    }
    let credentials = credentials.trim();
    if credentials.is_empty() {
        return Err(PrepareError::InvalidAuthorization(
            "empty Basic credentials".to_owned(),
        ));
    }
    let pair = if let Some((user, password)) = credentials.split_once(':') {
        format!("{user}:{password}")
    } else if let Some((user, password)) = credentials.split_once(' ') {
        format!("{user}:{password}")
    } else {
        // Already encoded (or a single opaque token): leave it untouched.
        return Ok(value.to_owned());
    };
    Ok(format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode(pair)
    ))
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic)] // fixed fixtures must succeed or fail loudly
mod tests {
    use std::{
        fs,
        path::{Path, PathBuf},
        sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        },
    };

    use restclient_core::{EnvironmentSet, Resolver, UnresolvedPolicy};
    use restclient_syntax::{parse_document, Template, TemplatePart};

    use super::{FileReader, PrepareError, RequestPreparer};
    use crate::SendOptions;

    fn literal(value: &str) -> Template {
        Template {
            parts: vec![TemplatePart::Text(value.to_owned())],
        }
    }

    fn setup(source: &str, root: PathBuf) -> RequestPreparer {
        let document = parse_document(source);
        RequestPreparer::new(
            root,
            Resolver::from_document(&document, EnvironmentSet::new()),
        )
    }

    fn first_block(source: &str) -> restclient_syntax::RequestBlock {
        let document = parse_document(source);
        let block = document
            .requests()
            .next()
            .expect("test source must contain a request")
            .clone();
        block
    }

    #[test]
    fn resolves_url_headers_and_raw_body() {
        let source = "@host = https://example.com\n\
                      ###\n\
                      POST {{host}}/api\n\
                      Content-Type: application/json\n\
                      X-Trace: {{trace}}\n\
                      \n\
                      {\"id\": \"{{id}}\"}";
        let document = parse_document(source);
        let mut resolver = Resolver::from_document(&document, EnvironmentSet::new());
        resolver.insert_file_variable("trace", literal("abc"));
        resolver.insert_file_variable("id", literal("42"));
        let preparer = RequestPreparer::new(PathBuf::from("/workspace"), resolver);
        let send = preparer
            .prepare(document.requests().next().expect("request"))
            .expect("prepare");
        assert_eq!(send.request.method, "POST");
        assert_eq!(send.request.url, "https://example.com/api");
        assert_eq!(send.request.header("x-trace"), Some("abc"));
        assert_eq!(send.request.body_text(), "{\"id\": \"42\"}");
    }

    #[test]
    fn encodes_basic_auth_and_passes_bearer_through() {
        let source = "###\nGET https://example.com/a\nAuthorization: Basic user:pass\n\
                      ###\nGET https://example.com/b\nAuthorization: Basic user pass\n\
                      ###\nGET https://example.com/c\nAuthorization: Bearer token123";
        let document = parse_document(source);
        let preparer = RequestPreparer::new(
            PathBuf::from("/workspace"),
            Resolver::from_document(&document, EnvironmentSet::new()),
        );
        let requests: Vec<_> = document
            .requests()
            .map(|block| preparer.prepare_request(block).expect("prepare"))
            .collect();
        assert_eq!(requests.len(), 3);
        assert_eq!(
            requests[0].header("authorization"),
            Some("Basic dXNlcjpwYXNz")
        );
        assert_eq!(
            requests[1].header("authorization"),
            Some("Basic dXNlcjpwYXNz")
        );
        assert_eq!(requests[2].header("authorization"), Some("Bearer token123"));
    }

    #[test]
    fn digest_credentials_are_kept_out_of_headers_and_debug() {
        let source = "###\nGET https://example.com/a\nAuthorization: Digest user:digest-secret\n\
                      ###\nGET https://example.com/b\nAuthorization: Digest user digest-secret\n";
        let document = parse_document(source);
        let preparer = RequestPreparer::new(
            PathBuf::from("/workspace"),
            Resolver::from_document(&document, EnvironmentSet::new()),
        );
        let requests: Vec<_> = document
            .requests()
            .map(|block| preparer.prepare_request(block).expect("prepare"))
            .collect();
        assert_eq!(requests.len(), 2);
        for request in &requests {
            assert_eq!(request.header("authorization"), None);
            assert!(request.digest_auth.is_some());
            let debug = format!("{request:?}");
            assert!(!debug.contains("digest-secret"), "debug: {debug}");
        }
    }

    #[test]
    fn graphql_body_gets_json_content_type() {
        let source = r#"POST https://example.com/graphql
X-Request-Type: GraphQL

{"query":"query { user(id: 1) { name } }","variables":{"id":1}}
"#;
        let preparer = setup(source, PathBuf::from("/workspace"));
        let request = preparer
            .prepare_request(&first_block(source))
            .expect("valid GraphQL body");
        assert_eq!(request.content_type(), Some("application/json"));
        assert_eq!(request.header("x-request-type"), Some("GraphQL"));
        assert!(request.body_text().contains("user(id: 1)"));

        let explicit = "###\nPOST https://example.com/graphql\nX-Request-Type: GraphQL\nContent-Type: application/graphql+json\n\n{\"query\":\"q\"}";
        let request = setup(explicit, PathBuf::from("/workspace"))
            .prepare_request(&first_block(explicit))
            .expect("explicit content type");
        assert_eq!(request.content_type(), Some("application/graphql+json"));
    }

    #[test]
    fn graphql_bodies_have_fixed_typed_errors() {
        let invalid_json =
            "###\nPOST https://example.com/graphql\nX-Request-Type: GraphQL\n\nnot json";
        let preparer = setup(invalid_json, PathBuf::from("/workspace"));
        assert!(matches!(
            preparer.prepare_request(&first_block(invalid_json)),
            Err(PrepareError::InvalidGraphQlJson { .. })
        ));

        let not_object = "###\nPOST https://example.com/graphql\nX-Request-Type: GraphQL\n\n[]";
        assert!(matches!(
            setup(not_object, PathBuf::from("/workspace"))
                .prepare_request(&first_block(not_object)),
            Err(PrepareError::InvalidGraphQlBody)
        ));

        let missing_query =
            "###\nPOST https://example.com/graphql\nX-Request-Type: GraphQL\n\n{\"query\":42}";
        assert!(matches!(
            setup(missing_query, PathBuf::from("/workspace"))
                .prepare_request(&first_block(missing_query)),
            Err(PrepareError::MissingGraphQlQuery)
        ));

        let bad_variables = "###\nPOST https://example.com/graphql\nX-Request-Type: GraphQL\n\n{\"query\":\"q\",\"variables\":\"secret-value\"}";
        let error = setup(bad_variables, PathBuf::from("/workspace"))
            .prepare_request(&first_block(bad_variables))
            .expect_err("invalid variables");
        assert!(matches!(error, PrepareError::InvalidGraphQlVariables));
        assert!(!error.to_string().contains("secret-value"));
    }

    #[test]
    fn bearer_value_is_unchanged() {
        let source = "GET https://example.com\nAuthorization: Bearer {{token}}";
        let document = parse_document(source);
        let mut resolver = Resolver::from_document(&document, EnvironmentSet::new());
        resolver.insert_file_variable("token", literal("t0ken"));
        let preparer = RequestPreparer::new(PathBuf::from("/workspace"), resolver);
        let request = preparer
            .prepare_request(document.requests().next().expect("request"))
            .expect("prepare");
        assert_eq!(request.header("authorization"), Some("Bearer t0ken"));
    }

    #[test]
    fn form_fields_are_percent_encoded() {
        let source = "POST https://example.com\n\
                      Content-Type: application/x-www-form-urlencoded\n\
                      \n\
                      name=hello world&path=a/b&token={{token}}";
        let document = parse_document(source);
        let mut resolver = Resolver::from_document(&document, EnvironmentSet::new());
        resolver.insert_file_variable("token", literal("x+y"));
        let preparer = RequestPreparer::new(PathBuf::from("/workspace"), resolver);
        let request = preparer
            .prepare_request(document.requests().next().expect("request"))
            .expect("prepare");
        assert_eq!(
            request.body_text(),
            "name=hello%20world&path=a%2Fb&token=x%2By"
        );
    }

    #[test]
    fn multipart_body_uses_crlf_and_resolves_parts() {
        let source = "POST https://example.com\n\
                      Content-Type: multipart/form-data; boundary=BOUNDARY\n\
                      \n\
                      --BOUNDARY\n\
                      Content-Disposition: form-data; name=\"field\"\n\
                      \n\
                      {{value}}\n\
                      --BOUNDARY--";
        let document = parse_document(source);
        let mut resolver = Resolver::from_document(&document, EnvironmentSet::new());
        resolver.insert_file_variable("value", literal("hello"));
        let preparer = RequestPreparer::new(PathBuf::from("/workspace"), resolver);
        let request = preparer
            .prepare_request(document.requests().next().expect("request"))
            .expect("prepare");
        let expected = "--BOUNDARY\r\nContent-Disposition: form-data; name=\"field\"\r\n\r\nhello\r\n--BOUNDARY--\r\n";
        assert_eq!(request.body_text(), expected);
    }

    #[test]
    fn directives_override_base_options_and_name_is_kept() {
        let source = "# @name login\n# @no-redirect\n# @no-cookie-jar\nGET https://example.com";
        let document = parse_document(source);
        let preparer = RequestPreparer::new(
            PathBuf::from("/workspace"),
            Resolver::from_document(&document, EnvironmentSet::new()),
        )
        .with_options(SendOptions::default().with_max_body_bytes(99));
        let send = preparer
            .prepare(document.requests().next().expect("request"))
            .expect("prepare");
        assert_eq!(send.request.name.as_deref(), Some("login"));
        assert!(!send.options.follow_redirects);
        assert!(!send.options.use_cookies);
        assert_eq!(send.options.max_body_bytes, 99);
    }

    #[test]
    fn unresolved_variable_is_typed_with_a_span() {
        let source = "GET https://example.com/{{missing}}";
        let preparer = setup(source, PathBuf::from("/workspace"));
        let error = preparer
            .prepare_request(&first_block(source))
            .expect_err("unresolved variable");
        let start = source.find("{{missing}}").expect("fixture");
        match error {
            PrepareError::Resolve {
                start: s, error, ..
            } => {
                assert_eq!(s, start);
                assert!(matches!(
                    error,
                    restclient_core::ResolveError::Unresolved { .. }
                ));
            }
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[test]
    fn warn_policy_substitutes_empty_strings() {
        let source = "GET https://example.com/{{missing}}";
        let document = parse_document(source);
        let resolver = Resolver::from_document(&document, EnvironmentSet::new())
            .with_unresolved_policy(UnresolvedPolicy::Warn);
        let preparer = RequestPreparer::new(PathBuf::from("/workspace"), resolver);
        let request = preparer
            .prepare_request(document.requests().next().expect("request"))
            .expect("warn does not block");
        assert_eq!(request.url, "https://example.com/");
    }

    #[test]
    fn rejects_non_http_urls_and_basic_auth_without_credentials() {
        let preparer = setup("GET ftp://example.com", PathBuf::from("/workspace"));
        assert!(matches!(
            preparer.prepare_request(&first_block("GET ftp://example.com")),
            Err(PrepareError::InvalidUrl { .. })
        ));
        let source = "GET https://example.com\nAuthorization: Basic {{empty}}";
        let document = parse_document(source);
        let mut resolver = Resolver::from_document(&document, EnvironmentSet::new());
        resolver.insert_file_variable("empty", literal(""));
        let preparer = RequestPreparer::new(PathBuf::from("/workspace"), resolver);
        let block = document.requests().next().expect("request").clone();
        assert!(matches!(
            preparer.prepare_request(&block),
            Err(PrepareError::InvalidAuthorization(_))
        ));
    }

    fn temp_root() -> PathBuf {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("restclient-prepare-{}-{id}", std::process::id()));
        let _ = fs::create_dir_all(&root);
        root
    }

    #[test]
    fn file_include_can_be_raw_or_processed() {
        let root = temp_root();
        fs::write(root.join("payload.json"), br#"{"id":"{{id}}"}"#).expect("write fixture");
        let raw = "POST https://example.com\n\n< ./payload.json";
        let processed = "POST https://example.com\n\n<@ ./payload.json";
        let make = |source: &str| {
            let document = parse_document(source);
            let mut resolver = Resolver::from_document(&document, EnvironmentSet::new());
            resolver.insert_file_variable("id", literal("7"));
            let preparer = RequestPreparer::new(root.clone(), resolver);
            let block = document.requests().next().expect("request").clone();
            preparer.prepare_request(&block).expect("prepare")
        };
        assert_eq!(make(raw).body_text(), r#"{"id":"{{id}}"}"#);
        assert_eq!(make(processed).body_text(), r#"{"id":"7"}"#);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn latin1_file_include_is_decoded() {
        let root = temp_root();
        fs::write(root.join("latin.txt"), b"caf\xe9").expect("write fixture");
        let source = "POST https://example.com\n\n<@latin1 ./latin.txt";
        let preparer = setup(source, root.clone());
        let request = preparer
            .prepare_request(&first_block(source))
            .expect("prepare");
        assert_eq!(request.body_text(), "café");
        let _ = fs::remove_dir_all(root);
    }

    struct FakeReader {
        files: Vec<(PathBuf, Vec<u8>)>,
        symlinks: Vec<PathBuf>,
    }

    fn lexical_normalize(path: &Path) -> PathBuf {
        let mut normalized = PathBuf::new();
        for component in path.components() {
            match component {
                std::path::Component::CurDir => {}
                std::path::Component::ParentDir => {
                    normalized.pop();
                }
                other => normalized.push(other.as_os_str()),
            }
        }
        normalized
    }

    impl FileReader for FakeReader {
        fn read(&self, path: &Path) -> std::io::Result<Vec<u8>> {
            self.files
                .iter()
                .find(|(candidate, _)| lexical_normalize(candidate) == lexical_normalize(path))
                .map(|(_, bytes)| bytes.clone())
                .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "missing"))
        }

        fn canonicalize(&self, path: &Path) -> std::io::Result<PathBuf> {
            Ok(lexical_normalize(path))
        }

        fn is_symlink(&self, path: &Path) -> std::io::Result<bool> {
            Ok(self
                .symlinks
                .iter()
                .any(|candidate| lexical_normalize(candidate) == lexical_normalize(path)))
        }
    }

    #[test]
    fn rejects_workspace_escape_and_symlinks() {
        let escape_source = "POST https://example.com\n\n< ../secret.txt";
        let preparer = RequestPreparer::with_reader(
            PathBuf::from("/workspace"),
            Resolver::new(),
            Arc::new(FakeReader {
                files: vec![(PathBuf::from("/workspace/secret.txt"), vec![1])],
                symlinks: Vec::new(),
            }),
        );
        let error = preparer
            .prepare_request(&first_block(escape_source))
            .expect_err("escape");
        assert!(matches!(error, PrepareError::WorkspaceEscape { .. }));

        let symlink_source = "POST https://example.com\n\n< ./link.txt";
        let preparer = RequestPreparer::with_reader(
            PathBuf::from("/workspace"),
            Resolver::new(),
            Arc::new(FakeReader {
                files: vec![(PathBuf::from("/workspace/link.txt"), vec![1])],
                symlinks: vec![PathBuf::from("/workspace/link.txt")],
            }),
        );
        let error = preparer
            .prepare_request(&first_block(symlink_source))
            .expect_err("symlink");
        assert!(matches!(error, PrepareError::Symlink { .. }));
    }

    #[test]
    fn unsupported_encoding_is_typed() {
        let root = temp_root();
        fs::write(root.join("file.txt"), b"hello").expect("write fixture");
        let source = "POST https://example.com\n\n<@utf16 ./file.txt";
        let preparer = setup(source, root.clone());
        assert!(matches!(
            preparer.prepare_request(&first_block(source)),
            Err(PrepareError::UnsupportedEncoding(_))
        ));
        let _ = fs::remove_dir_all(root);
    }
}
