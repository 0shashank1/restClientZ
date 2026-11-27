//! Abstract syntax types for `.http` documents.
//!
//! The shape follows the sketch in `prompt.md` §5.1. Every node that can be
//! the subject of a diagnostic carries a byte [`Span`]; values that may
//! contain `{{variable}}` templates use [`Template`] rather than plain
//! strings. This module performs no parsing and performs no I/O.

use crate::Span;

/// A value together with the byte span it occupies in the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Spanned<T> {
    /// The parsed value.
    pub value: T,
    /// Byte span covering the value in the original source.
    pub span: Span,
}

impl<T> Spanned<T> {
    /// Attaches a span to a value.
    #[must_use]
    pub const fn new(value: T, span: Span) -> Self {
        Self { value, span }
    }
}

/// A complete `.http` document.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Document {
    /// File variables and requests, in source order.
    pub items: Vec<Item>,
    /// Length of the source in bytes; useful for validating spans.
    pub source_len: usize,
}

impl Document {
    /// Iterates over the requests in this document, ignoring file variables.
    pub fn requests(&self) -> impl Iterator<Item = &RequestBlock> {
        self.items.iter().filter_map(|item| match item {
            Item::Request(request) => Some(request.as_ref()),
            Item::FileVariable(_) => None,
        })
    }
}

/// A top-level item of a `.http` document.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Item {
    /// A `@name = value` declaration.
    FileVariable(FileVar),
    /// A request block, optionally named with `# @name`.
    ///
    /// Boxed because a request is much larger than a file variable; this
    /// keeps every `Item` a reasonable size and satisfies Clippy's
    /// `large_enum_variant` lint.
    Request(Box<RequestBlock>),
}

/// A file-scoped variable declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileVar {
    /// Span covering the whole declaration.
    pub span: Span,
    /// Variable name.
    pub name: Spanned<String>,
    /// Value, which may contain variable references.
    pub value: Template,
}

/// One request, from its `###` separator (or start of file) to the next block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestBlock {
    /// Span covering the whole block.
    pub span: Span,
    /// Name from `# @name`, used for request variables and response storage.
    pub name: Option<Spanned<String>>,
    /// Request-level directives such as `@no-redirect`.
    pub directives: Vec<Directive>,
    /// HTTP method; defaults to GET when the request line omits it.
    pub method: Spanned<Method>,
    /// Target URL, which may contain variable references and continuations.
    pub target: Spanned<Template>,
    /// Explicit `HTTP/1.1`-style version on the request line.
    pub version: Option<Spanned<String>>,
    /// Request headers in source order.
    pub headers: Vec<Header>,
    /// Body after the blank line separating headers from content.
    pub body: Option<Spanned<Body>>,
}

impl RequestBlock {
    /// Finds a header by name, case-insensitively.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&Header> {
        self.headers.iter().find(|header| header.is(name))
    }
}

/// The parsed first line of a request, including URL continuations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestLine {
    /// Span from the request line to the last continuation line.
    pub span: Span,
    /// HTTP method; GET when the line starts with a URL.
    pub method: Spanned<Method>,
    /// Target URL, with continuation lines appended without separators.
    pub target: Spanned<Template>,
    /// Explicit `HTTP/1.1`-style version, when present.
    pub version: Option<Spanned<String>>,
}

/// A request-level `# @directive` (or `// @directive`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Directive {
    /// Span covering the directive line.
    pub span: Span,
    /// Directive kind.
    pub kind: DirectiveKind,
    /// Raw argument text, for directives that take one.
    pub argument: Option<String>,
    /// Span of the argument within the directive line.
    pub argument_span: Option<Span>,
}

/// Known request directives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DirectiveKind {
    /// `# @name <name>`.
    Name,
    /// `# @no-redirect`.
    NoRedirect,
    /// `# @no-cookie-jar`.
    NoCookieJar,
    /// `# @note <text>`.
    Note,
    /// `# @env <name>` file-level environment override.
    Env,
    /// `# @prompt <var> [description]` (P1).
    Prompt,
}

/// An HTTP method, including custom verbs understood only by our parser.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Method {
    /// GET (also the default when the method is omitted).
    Get,
    /// HEAD.
    Head,
    /// POST.
    Post,
    /// PUT.
    Put,
    /// PATCH.
    Patch,
    /// DELETE.
    Delete,
    /// OPTIONS.
    Options,
    /// TRACE.
    Trace,
    /// CONNECT.
    Connect,
    /// Any other verb, preserved verbatim.
    Custom(String),
}

impl Method {
    /// Returns the method name as it should be sent on the wire.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Get => "GET",
            Self::Head => "HEAD",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
            Self::Options => "OPTIONS",
            Self::Trace => "TRACE",
            Self::Connect => "CONNECT",
            Self::Custom(name) => name,
        }
    }
}

impl std::fmt::Display for Method {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.name())
    }
}

/// A `Name: value` request or multipart header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// Span covering the header line.
    pub span: Span,
    /// Header name.
    pub name: Spanned<String>,
    /// Header value, which may contain variable references.
    pub value: Spanned<Template>,
}

impl Header {
    /// Returns true when the header name matches `name` case-insensitively.
    #[must_use]
    pub fn is(&self, name: &str) -> bool {
        self.name.value.eq_ignore_ascii_case(name)
    }
}

/// A template is a sequence of literal text and variable references.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Template {
    /// Parts in source order; concatenation reproduces the resolved value.
    pub parts: Vec<TemplatePart>,
}

/// One piece of a [`Template`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum TemplatePart {
    /// Literal text. An escaped `\{{` contributes a literal `{{`.
    Text(String),
    /// A `{{...}}` variable reference.
    Variable(VarRef),
}

/// A `{{...}}` reference, including system variables and request paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarRef {
    /// Span covering the braces and their contents.
    pub span: Span,
    /// Expression inside the braces, resolved by `restclient-core`.
    pub expression: String,
}

/// The content after a blank line following the headers.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Body {
    /// Raw text, including JSON, XML and GraphQL.
    Raw(Template),
    /// A `< ./path` file include.
    File {
        /// Path to the file, which may contain variables.
        path: Template,
        /// Whether `<@` requested variable processing of the file content.
        process_vars: bool,
        /// Optional encoding from `<@latin1 ./file`.
        encoding: Option<String>,
    },
    /// `application/x-www-form-urlencoded` fields.
    Form(Vec<Field>),
    /// `multipart/form-data` with an explicit boundary.
    Multipart {
        /// Boundary from the Content-Type header.
        boundary: String,
        /// Parts in source order.
        parts: Vec<Part>,
    },
}

/// One `application/x-www-form-urlencoded` field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// Span covering the field line.
    pub span: Span,
    /// Field name.
    pub name: Spanned<String>,
    /// Field value, which may contain variable references.
    pub value: Template,
}

/// One part of a multipart body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// Span covering the part, including its boundary marker.
    pub span: Span,
    /// Part-specific headers, typically `Content-Disposition`.
    pub headers: Vec<Header>,
    /// Part content; a file include is represented by [`Body::File`].
    pub body: Spanned<Body>,
}

#[cfg(test)]
mod tests {
    use super::{
        Body, Directive, DirectiveKind, Document, FileVar, Header, Item, Method, RequestBlock,
        Span, Spanned, Template, TemplatePart, VarRef,
    };

    fn request_with_content_type(content_type: &str) -> RequestBlock {
        let value = Template {
            parts: vec![TemplatePart::Text(content_type.to_owned())],
        };
        RequestBlock {
            span: Span::new(0, 10),
            name: Some(Spanned::new("login".to_owned(), Span::new(4, 9))),
            directives: vec![Directive {
                span: Span::new(0, 20),
                kind: DirectiveKind::NoRedirect,
                argument: None,
                argument_span: None,
            }],
            method: Spanned::new(Method::Post, Span::new(11, 15)),
            target: Spanned::new(Template::default(), Span::new(16, 20)),
            version: None,
            headers: vec![Header {
                span: Span::new(21, 50),
                name: Spanned::new("Content-Type".to_owned(), Span::new(21, 33)),
                value: Spanned::new(value, Span::new(35, 50)),
            }],
            body: Some(Spanned::new(
                Body::Raw(Template::default()),
                Span::new(52, 52),
            )),
        }
    }

    #[test]
    fn document_filters_requests_and_file_variables() {
        let document = Document {
            items: vec![
                Item::FileVariable(FileVar {
                    span: Span::new(0, 12),
                    name: Spanned::new("host".to_owned(), Span::new(0, 4)),
                    value: Template::default(),
                }),
                Item::Request(Box::new(request_with_content_type("application/json"))),
            ],
            source_len: 100,
        };
        let requests: Vec<_> = document.requests().collect();
        assert_eq!(requests.len(), 1);
        assert_eq!(
            requests[0].name.as_ref().map(|name| name.value.as_str()),
            Some("login")
        );
    }

    #[test]
    fn header_lookup_is_case_insensitive() {
        let request = request_with_content_type("application/json");
        assert_eq!(
            request
                .header("content-type")
                .map(|header| header.is("CONTENT-TYPE")),
            Some(true)
        );
        assert!(request.header("authorization").is_none());
    }

    #[test]
    fn method_names_cover_known_and_custom_verbs() {
        assert_eq!(Method::Get.name(), "GET");
        assert_eq!(Method::Patch.name(), "PATCH");
        assert_eq!(Method::Custom("PROPFIND".to_owned()).name(), "PROPFIND");
        assert_eq!(
            Method::Custom("PROPFIND".to_owned()).to_string(),
            "PROPFIND"
        );
    }

    #[test]
    fn templates_distinguish_literal_text_from_variables() {
        let template = Template {
            parts: vec![
                TemplatePart::Text("{{literal}}".to_owned()),
                TemplatePart::Variable(VarRef {
                    span: Span::new(11, 16),
                    expression: "$guid".to_owned(),
                }),
            ],
        };
        assert!(matches!(template.parts[0], TemplatePart::Text(_)));
        assert!(matches!(template.parts[1], TemplatePart::Variable(_)));
    }
}
