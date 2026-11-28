; Printed by cartan-syntax from the grammar value. Do not edit.

[
  "and"
  "as"
  "but"
  "each"
  "else"
  "fiber"
  "fn"
  "fold"
  "for"
  "if"
  "in"
  "init"
  "kind"
  "locked"
  "match"
  "namespace"
  "not"
  "of"
  "or"
  "param"
  "periodic"
  "protocol"
  "reduce"
  "run"
  "state"
  "step"
  "tap"
  "texture"
  "use"
  "when"
  "while"
  "with"
] @keyword

[
  "!="
  "*"
  "+"
  "-"
  "->"
  "."
  ".."
  "..="
  "/"
  "//"
  ":"
  "::"
  ":="
  "<"
  "<-"
  "<="
  "<>"
  "="
  "=="
  "=>"
  ">"
  ">="
  "?"
  "??"
  "@"
  "^"
  "|"
] @operator

[
  "("
  ")"
  "["
  "]"
  "{"
  "}"
] @punctuation.bracket

[
  ","
  ";"
] @punctuation.delimiter

; The structural highlights, read off the tree. The keyword, operator and
; punctuation lists above are printed from the grammar value.

(comment) @comment

(string) @string
(triple_string) @string
(template_string) @string
(escape) @string.escape
(brace_escape) @string.escape
(format_spec) @string.special
(substitution
  "{" @punctuation.special
  "}" @punctuation.special)

(number) @number
(boolean) @boolean
(none) @constant.builtin

(doc_declaration
  text: (triple_string) @comment.doc)

(function_definition
  name: (identifier) @function)
(call_expression
  function: (identifier) @function)
(call_expression
  function: (qualified_identifier
    name: (identifier) @function))

(fiber_declaration
  name: (identifier) @type)
(kind_declaration
  name: (identifier) @type)
(protocol_declaration
  name: (identifier) @type)
(fiber_type
  name: (identifier) @type)
(fiber_type
  name: (qualified_identifier
    name: (identifier) @type))
(constructor_pattern
  head: (identifier) @type)
(variant
  name: (identifier) @variant)
(match_arm
  variant: (identifier) @variant)
(step_arm
  variant: (identifier) @variant)
; a step arm's command, and the Param it assigns
(command
  name: (identifier) @function)
(command
  parameter: (identifier) @variable.special)
(component
  name: (identifier) @property)
; a braced kind's member that states its kind is a struct's entry or a
; Sum's payload variant; one written bare can only be a unit variant
(kind_member
  name: (identifier) @property
  type: (_))
(kind_member
  !type
  name: (identifier) @variant
  (#not-eq? @variant "None"))
; a bare `None` is the absence alternative of the member before it
(kind_member
  !type
  name: (identifier) @type
  (#eq? @type "None"))
(map_entry
  key: (identifier) @property)

(port_declaration
  name: (identifier) @variable.special)
(parameter
  name: (identifier) @variable.parameter)
