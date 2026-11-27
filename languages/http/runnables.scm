; One gutter ▶ per request, anchored on the `###` separator. As with the
; outline query, this avoids depending on grammar `request` nodes, which
; require a method from a fixed list (DECISIONS.md#D-017).
;
; `http-request` is the tag that a workspace `.zed/tasks.json` can bind to
; (DECISIONS.md#D-015/D-019). Capture names beginning with `_` are not exposed
; as ZED_CUSTOM_* task variables.

(
  (comment) @run @_separator
  (#match? @_separator "^###")
  (#set! tag http-request)
)
