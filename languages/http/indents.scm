; Request lines, separators and file-variable declarations always start at
; column 0. Using only @outdent keeps a new line from inheriting indentation
; from a preceding body — body bytes are sent verbatim, so auto-indent inside
; a body would change the request (DECISIONS.md#D-023).

(method) @outdent
(variable_declaration) @outdent

((comment) @outdent
  (#match? @outdent "^###"))
