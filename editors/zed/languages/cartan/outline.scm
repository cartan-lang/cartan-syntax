(function_definition
  name: (identifier) @name) @item

(binding
  name: (identifier) @name) @item

(port_declaration
  kind: _ @context
  name: (identifier) @name) @item

(fiber_declaration
  "fiber" @context
  name: (identifier) @name) @item

(kind_declaration
  "kind" @context
  name: (identifier) @name) @item

(protocol_declaration
  "protocol" @context
  name: (identifier) @name) @item

(module_definition
  "module" @context
  name: (identifier) @name) @item

(step_block
  "step" @name) @item

(screen_block
  "screen" @name) @item

(service_block
  "service" @context
  name: (identifier) @name) @item

(terminal_block
  "terminal" @name) @item
