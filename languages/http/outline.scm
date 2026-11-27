; One outline item per request, anchored on the `###` separator rather than a
; `request` node. The pinned grammar requires a method from a fixed list, while
; our Rust parser allows the method to be omitted, so request-node anchoring
; would drop valid requests from the outline (DECISIONS.md#D-017).
;
; `@name` is the outline label (the separator text, e.g. "### login") and
; `@item` is the jump target at the start of the request block.

((comment) @name @item
  (#match? @name "^###"))
