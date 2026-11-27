//! Hand-written, error-tolerant parser for `.http` and `.rest` documents.
//!
//! This crate is pure: it performs no I/O and has no async runtime. It will
//! own the AST, byte spans, templates and diagnostics from M2 onward. The
//! tree-sitter grammar used by Zed is for highlighting only; this parser is
//! the semantic source of truth for the LSP and CLI.

#![forbid(unsafe_code)]

mod ast;
mod block;
mod lexer;
mod position;

pub use ast::{
    Body, Directive, DirectiveKind, Document, Field, FileVar, Header, Item, Method, Part,
    RequestBlock, Spanned, Template, TemplatePart, VarRef,
};
pub use block::{split_blocks, Block};
pub use lexer::{lex_lines, line_text, separator_title, Line, LineKind};
pub use position::{LineIndex, Position, Span};
