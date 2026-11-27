; Highlight query for saved .httpresp documents.
; Node names and fields come from the `http_message` grammar in
; x-amz/tree-sitter-http at commit
; 277c2b10257f06f272e5d647acfb19f5b3ef4f4e (DECISIONS.md#D-024).
; The status line is the grammar's `response` node; saved documents contain
; exactly one response at the top level.

(response
  version: (version) @constant
  status: (status_code) @number
  reason: (reason_phrase) @string)

(header
  name: (header_name) @property
  value: (value) @string)

(":" @punctuation.delimiter)

; The LSP's `# duration: ...` summary line is parsed as a header by this
; wire grammar, so it is highlighted like the other headers.

(ERROR) @error
