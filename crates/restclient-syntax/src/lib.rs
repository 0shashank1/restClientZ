//! Hand-written, error-tolerant parser for `.http` and `.rest` documents.
//!
//! This crate is pure: it performs no I/O and has no async runtime. It will
//! own the AST, byte spans, templates and diagnostics from M2 onward. The
//! tree-sitter grammar used by Zed is for highlighting only; this parser is
//! the semantic source of truth for the LSP and CLI.

#![forbid(unsafe_code)]

mod ast;
mod block;
mod body;
mod curl_import;
mod diagnostics;
mod headers;
mod lexer;
mod parser;
mod position;
mod request;
mod template;
mod variables;

pub use ast::{
    Body, Directive, DirectiveKind, Document, Field, FileVar, Header, Item, Method, Part,
    RequestBlock, RequestLine, Spanned, Template, TemplatePart, VarRef,
};
pub use block::{split_blocks, Block};
pub use body::parse_body;
pub use curl_import::{curl_to_http, CurlImportError, CurlImportErrorKind};
pub use diagnostics::{diagnose_document, Diagnostic, DiagnosticCode, Severity};
pub use headers::{header_value_text, parse_headers, HeaderBlock};
pub use lexer::{lex_lines, line_text, separator_title, Line, LineKind};
pub use parser::{
    parse_document, parse_document_with_diagnostics, parse_request_block, ParseResult,
};
pub use position::{LineIndex, Position, Span};
pub use request::{parse_request_line, request_headers_start};
pub use template::parse_template;
pub use variables::parse_file_variable;
