; Printed by cartan-syntax from the grammar value. Do not edit.

[
  "and"
  "but"
  "each"
  "else"
  "fiber"
  "fn"
  "fold"
  "for"
  "if"
  "in"
  "kind"
  "match"
  "module"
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
  "texture"
  "use"
  "while"
] @keyword

[
  "!="
  "*"
  "+"
  "-"
  "->"
  ".."
  "..="
  "/"
  "//"
  ":"
  "::"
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
(local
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
; a step arm's or a run block's command
(command
  name: (identifier) @function)
(command
  name: "step" @function)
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
(port_declaration
  "data" @keyword)
(private_state
  name: (identifier) @variable.special)
(service_block
  "service" @keyword
  name: (identifier) @variable.special)
(service_channel
  ["request" "reply"] @keyword)
(service_reply
  "reply" @keyword)
(screen_window
  "window" @keyword)
(screen_block
  "screen" @keyword)
(terminal_block
  "terminal" @keyword)
(screen_block
  "at" @keyword
  time: (identifier) @variable.parameter)
(screen_block
  "with" @keyword
  session: (identifier) @variable.parameter)
(handle_block
  "handle" @keyword
  event: (identifier) @variable.parameter)
(screen_step
  "every" @keyword)
(parameter
  name: (identifier) @variable.parameter)
