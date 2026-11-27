; Inject JSON/HTML/XML highlighting into the body of a saved .httpresp
; document. The http_message grammar puts a Content-Type header into the
; `content_type` field and the response body bytes into `body`; Zed resolves
; the lowercase language names to its built-in languages (D-020/D-024).
;
; A document without Content-Type is sniffed from the body's first line, so
; bodies from servers that omit the header still get highlighting. The
; patterns are ordered JSON, HTML, XML: a doctype is HTML, any other `<` is
; XML.

; JSON by Content-Type (application/json, text/json, any +json suffix).
(
  (response
    content_type: (header value: (value) @_type)
    body: (body) @injection.content)
  (#match? @_type "(?i)json")
  (#set! injection.language "json"))

; HTML by Content-Type (text/html, application/xhtml+xml).
(
  (response
    content_type: (header value: (value) @_type)
    body: (body) @injection.content)
  (#match? @_type "(?i)(html|xhtml)")
  (#set! injection.language "html"))

; XML by Content-Type, excluding XHTML (claimed by the HTML pattern above).
(
  (response
    content_type: (header value: (value) @_type)
    body: (body) @injection.content)
  (#match? @_type "(?i)xml")
  (#not-match? @_type "(?i)xhtml")
  (#set! injection.language "xml"))

; Sniffed JSON when no Content-Type was returned.
(
  (response
    !content_type
    body: (body) @injection.content)
  (#match? @injection.content "^[ \\t]*[{\\[]")
  (#set! injection.language "json"))

; Sniffed HTML when no Content-Type was returned.
(
  (response
    !content_type
    body: (body) @injection.content)
  (#match? @injection.content "^[ \\t]*<(![Dd][Oo][Cc][Tt][Yy][Pp][Ee][ \\t]+[Hh][Tt][Mm][Ll]|[Hh][Tt][Mm][Ll])")
  (#set! injection.language "html"))

; Sniffed generic XML when no Content-Type was returned.
(
  (response
    !content_type
    body: (body) @injection.content)
  (#match? @injection.content "^[ \\t]*<")
  (#set! injection.language "xml"))
