; Inject JSON/XML/GraphQL highlighting into request bodies based on headers.
; Language names are resolved with Zed's language_for_name_or_extension, so the
; lowercase forms below match the built-in/extension languages "JSON", "XML"
; and "GraphQL" by name or file suffix (DECISIONS.md#D-020).
;
; Header value nodes include leading whitespace and the trailing newline, so
; value predicates deliberately avoid `^`/`$` anchors.
;
; The pinned grammar only produces json_body for a body starting with `{\n` or
; `[\n`, xml_body for a body with an XML declaration, and graphql_body for a
; body starting with `query`/`mutation`. See DECISIONS.md#D-017.

; JSON by Content-Type.
(
  (request
    (header
      name: (name) @_ct_name
      value: (value) @_ct_value)
    (#match? @_ct_name "(?i)^content-type$")
    (#match? @_ct_value "(?i)application/json|[+]json")
    (json_body) @injection.content)
  (#set! injection.language "json")
)

; XML by Content-Type.
(
  (request
    (header
      name: (name) @_ct_name
      value: (value) @_ct_value)
    (#match? @_ct_name "(?i)^content-type$")
    (#match? @_ct_value "(?i)(application|text)/xml|[+]xml")
    (xml_body) @injection.content)
  (#set! injection.language "xml")
)

; GraphQL by Content-Type.
(
  (request
    (header
      name: (name) @_ct_name
      value: (value) @_ct_value)
    (#match? @_ct_name "(?i)^content-type$")
    (#match? @_ct_value "(?i)application/graphql")
    (graphql_body) @injection.content)
  (#set! injection.language "graphql")
)

; GraphQL by the X-Request-Type convention documented in SYNTAX.md §7.
(
  (request
    (header
      name: (name) @_rt_name
      value: (value) @_rt_value)
    (#match? @_rt_name "(?i)^x-request-type$")
    (#match? @_rt_value "(?i)graphql")
    (graphql_body) @injection.content)
  (#set! injection.language "graphql")
)
