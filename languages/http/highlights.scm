; Highlight queries for the pinned rest-nvim/tree-sitter-http grammar.
; Node names and fields are taken from grammar.js at commit
; e061995f0caf2fa30f68fa1fdf2c08bcbd4629a8 (see DECISIONS.md#D-017).
; Captures are limited to those Zed themes support (zed.dev/docs/extensions/languages.md).

; `###` separators and `# @name` directives are `comment` nodes in this grammar.
(comment) @comment

; Request line and URL components.
(method) @keyword
(http_version) @constant
(scheme) @keyword
(host) @string
(port) @number
(path) @string
(authority) @string
(query_param key: (key) @property)
(query_param value: (value) @string)
(fragment identifier: (identifier) @string)

; Response status line (used by the http-response document as well).
(status_code) @number
(status_text) @string

; Headers.
(header name: (name) @property)
(header value: (value) @string)

; Variables and file variable declarations.
(variable name: (identifier) @variable.special)
(variable_declaration name: (identifier) @variable)
(variable_declaration value: (number) @number)
(variable_declaration value: (boolean) @boolean)
(variable_declaration value: (string) @string)
(pair name: (identifier) @property)
(pair value: (identifier) @string)

; Bodies: form fields and file includes.
(form_data name: (identifier) @property)
(form_data value: (value) @string)
(external_body file_path: (path) @string.special)

; Query delimiters.
("?" @punctuation.special)
("&" @punctuation.special)
