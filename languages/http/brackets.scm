; Highlight the braces of {{variables}}. JSON/XML/GraphQL brackets are handled
; by the embedded-language injections (DECISIONS.md#D-020). Matching and
; auto-closing for literal braces/parens is configured in config.toml.

("{{" @open "}}" @close)
