/**
 * tree-sitter-cartan — a grammar for cartan documents (`.cart`).
 *
 * **This file is generated.** The standalone `cartan-syntax` crate
 * prints it from `src/grammar.rs`, the same grammar its concrete
 * syntax parser reads directly; edit that Rust source. The crate's
 * tests generate the parser from the same value and compare its
 * trees with the interpreter's on one-line fixtures, which is
 * evidence of agreement on those fixtures and no more.
 *
 * A newline is a token here, and separates wherever a comma does,
 * at every depth. A line continues where it has not finished
 * speaking — after an operator, an opener or a keyword wanting an
 * expression, newlines are allowed — and a line opening with an
 * infix operator continues the line above. The external scanner,
 * `src/scanner.c`, reads both rules: it returns a newline only
 * where the parser can take a separator and the next line opens
 * with no continuation, and the newline is whitespace elsewhere.
 * A token that only begins an expression is no continuation, so
 * `[0..4\n ..8]` keeps its two axes. A word operator opening a
 * line — `but`, `and`, `or` — continues it only with
 * whitespace after the word, which is what keeps `button = 2` on
 * a fresh line a binding, and `+` and `-` do the same: `+ b` opening
 * a line continues a sum, while `-2` written against its operand
 * begins a fresh item, so `[1\n -2\n 3]` keeps its three items.
 */

module.exports = grammar({
  name: "cartan",

  extras: ($) => [/[ \t\r]+/, $.comment, /\n/],

  externals: ($) => [
    $._newline,
    $._no_operand,
    $._bare_operand,
    "else",
    "+",
    "-",
    token(/\*/),
    token(/:/),
    $._error_sentinel,
  ],

  word: ($) => $._word,

  conflicts: ($) => [
    [$.texture_expression, $._expression],
    [$._expression, $._pattern],
    [$._expression, $.map_sub_pattern],
    [$._expression, $._pattern, $.map_sub_pattern],
    [$.parameter, $.constructor_pattern],
    [$._expression, $.component_key],
    [$._expression, $.component_key, $.position_pair],
    [$.fiber_type, $._pattern],
    [$.fiber_type, $._expression],
    [$.fiber_type, $._expression, $._pattern],
    [$._pattern, $.map_entry],
    [$._pattern, $.map_sub_pattern, $.map_entry],
    [$.range_to, $.open_range],
    [$.fiber_type, $.signature_type],
    [$.variant, $.fiber_type],
    [$.variant, $._expression],
    [$.kind_member, $._expression, $._pattern, $.map_sub_pattern],
    [$.kind_member, $._expression, $.map_sub_pattern],
    [$.kind_member, $._expression],
    [$.kind_member, $._expression, $._pattern],
    [$.kind_member, $.map_sub_pattern],
    [$.member_type],
  ],

  rules: {
    // items separated by newlines alone; an item that does not parse becomes an error node that ends at a line's end after its diagnostic, where its brackets are closed or the next line starts no further in than it, and the next item is read
    source_file: ($) =>
      optional(
        seq($._item_line, repeat(seq(repeat1($._newline), $._item_line))),
      ),

    comment: (_) => token(seq("#", /[^\n]*/)),

    _item_line: ($) => $._item,

    _item: ($) =>
      choice(
        $.screen_block,
        $.service_block,
        $.terminal_block,
        $.port_declaration,
        $._definition,
        $.step_block,
        $.run_block,
      ),

    _definition: ($) =>
      choice(
        $.doc_declaration,
        $.use_declaration,
        $.module_definition,
        $.fiber_declaration,
        $.kind_declaration,
        $.protocol_declaration,
        $.pattern_binding,
        $.function_definition,
        $.binding,
      ),

    // `"""prose"""` standing alone — a doc string. It
    // is a declaration rather than a binding: no name, no node in the
    // graph, no part in evaluation. Standing first it is the document's
    // prose; standing above a binding, a function, a fiber or a struct
    // it is that declaration's prose. Which one it is is positional, so
    // the grammar accepts the literal as an item anywhere and the source
    // tree places it, refusing one standing above anything else.
    doc_declaration: ($) => field("text", $.triple_string),

    // Select a name, a member or a group of members. A block can hold several selections.
    use_declaration: ($) =>
      seq(
        "use",
        choice(
          $.use_path,
          seq(
            "{",
            repeat(choice(",", $._newline)),
            $.use_path,
            repeat(seq(repeat1(choice(",", $._newline)), $.use_path)),
            repeat(choice(",", $._newline)),
            "}",
          ),
        ),
      ),

    // `hydro`, `hydro::euler::flux`, `hydro::{mass, energy}` or `hydro::*`.
    use_path: ($) =>
      seq(
        field("head", $.identifier),
        repeat(seq("::", field("member", $.identifier))),
        optional(seq("::", field("imports", $.import_list))),
      ),

    import_list: ($) =>
      choice(
        "*",
        seq(
          "{",
          repeat(choice(",", $._newline)),
          field("name", $.identifier),
          repeat(
            seq(repeat1(choice(",", $._newline)), field("name", $.identifier)),
          ),
          repeat(choice(",", $._newline)),
          "}",
        ),
      ),

    // A named scope of definitions, nested modules and selections.
    module_definition: ($) =>
      seq(
        "module",
        field("name", $.identifier),
        "{",
        repeat(choice(",", $._newline)),
        optional(
          seq(
            $._definition,
            repeat(seq(repeat1(choice(",", $._newline)), $._definition)),
            repeat(choice(",", $._newline)),
          ),
        ),
        "}",
      ),

    // `data name = literal` declares writable document data. A
    // `param name = expr` belongs
    // to the text and its value is its default; a `state` belongs to
    // the run and its value is its initializer, which may be a braced
    // body. A port states an optional fiber after `:`,
    // `state x: Vector<Real, 2>|None = vec(0, 0)`, and its value is
    // held to it. What a default or an initializer may read, analysis
    // states.
    port_declaration: ($) =>
      choice(
        seq(
          field("kind", "param"),
          field("name", $.identifier),
          optional(seq(":", field("type", $.type_annotation))),
          "=",
          field("value", $._expression),
        ),
        seq(
          field("kind", "state"),
          field("name", $.identifier),
          optional(seq(":", field("type", $.type_annotation))),
          "=",
          field("value", $._expression),
        ),
        seq(
          field("kind", token("data")),
          field("name", $.identifier),
          optional(seq(":", field("type", $.type_annotation))),
          "=",
          field("value", $._expression),
        ),
      ),

    // `fiber Cons = (D: Real, S: Vector<Real, 2>, tau: Real)` and
    // `fiber Shape = (A: Real | B: Vector<Real, 3>)` — a fiber
    // declaration: a product's components separated by `,`
    // , a sum's variants separated by `|`
    // , each a name and a fiber type inside the named
    // parens the value form already uses — a variant written as a
    // bare name taking no payload, so `fiber Mode = (Binary |
    // Single)` is an enumeration. A product states at least one
    // component and a sum at least two variants, and no name twice,
    // which a later analysis stage states. `fiber Cell<k> = (at: [Int; k],
    // v: Vector<Real, k>)` names a width parameter after the name,
    // which the component fibers read.
    //
    // **A fiber's field kinds determine its algebra**, which a later
    // analysis stage states; the declaration writes no algebra word.
    fiber_declaration: ($) =>
      seq(
        "fiber",
        field("name", $.identifier),
        optional(seq("<", field("param", $.identifier), ">")),
        "=",
        choice(
          seq(
            "(",
            repeat(choice(",", $._newline)),
            field("variant", $.variant),
            repeat1(seq(alias(token(/\|/), "|"), field("variant", $.variant))),
            repeat(choice(",", $._newline)),
            ")",
          ),
          seq(
            "(",
            repeat(choice(",", $._newline)),
            optional(
              seq(
                field("component", $.component),
                repeat(
                  seq(
                    repeat1(choice(",", $._newline)),
                    field("component", $.component),
                  ),
                ),
                repeat(choice(",", $._newline)),
              ),
            ),
            ")",
          ),
        ),
      ),

    // `kind State = { iter: Int, time: Real, cons: Array<Conserved, 2> }`
    // and `kind Outcome = { ok: Int | retry }` — a name for a braced
    // kind, a struct's entries or a Sum's variants, standing wherever
    // a type annotation stands. It is a declaration and no node: a
    // document that states one shape at several binding sites writes
    // the braces once.
    //
    // **It is an alias.** Braces build a struct and parens build a
    // fiber, so a struct's alias has no call form and `State(…)`
    // refuses, naming the brace literal that builds one; a Sum's alias
    // heads its constructors, `Outcome(ok: 1)` and `Outcome(retry)`, as
    // a sum fiber's does.
    kind_declaration: ($) =>
      seq(
        "kind",
        field("name", $.identifier),
        "=",
        field("roster", $.kind_type),
      ),

    // `{ iter: Int, cons: Array<Conserved, 2> }` and `{ ok: Int | retry }`
    // — a braced kind written where a type stands: a struct's entries,
    // separated by `,` or a newline, or a Sum's variants, separated by
    // `|`. Each member is a bare name and, where it holds one, the
    // kind it holds, in the order the text writes them. A struct is
    // the Map literal read backwards, as the brace pattern is, and
    // both forms nest.
    //
    // **Parens describe a fiber and braces a general kind.** A fiber
    // is plain old data at a site, and a struct or a braced Sum holds
    // whole values, an Array among them, so the bracket tells the two
    // apart even where every member is a fiber; that a braced kind is
    // refused wherever a fiber is required, a later analysis stage
    // states.
    //
    // **`| None` is the absence alternative of the member before it**,
    // never a variant: `{ y: Real | None }` is a struct whose entry may
    // be absent, and `{ ok: Int | None | retry }` a Sum whose `ok`
    // payload may be. `None` is a name like any other here, so the
    // roster is one run of members and separators, and source
    // normalization reads each `| None`, states which form the roster
    // is, and refuses one that writes both separators.
    kind_type: ($) =>
      seq(
        "{",
        repeat(choice(",", $._newline)),
        optional(
          seq(
            field("member", $.kind_member),
            repeat(
              seq(
                choice(
                  alias(token(/\|/), "|"),
                  repeat1(choice(",", $._newline)),
                ),
                field("member", $.kind_member),
              ),
            ),
            repeat(choice(",", $._newline)),
          ),
        ),
        "}",
      ),

    // `iter: Int`, `ok: Int` and `retry` — one member of a braced kind:
    // its name, and the kind it holds where it holds one. A struct's
    // entry states its kind; a Sum's variant written as a bare name
    // takes no payload. An entry may state a function signature in
    // place of a kind, `pressure: (Real, Real) -> Real`, which makes
    // the struct type a protocol: what is required of a struct that
    // holds functions. That a struct states at least one entry and no
    // key twice, and a Sum no variant twice, a later analysis stage
    // states.
    kind_member: ($) =>
      seq(
        field("name", $.identifier),
        optional(seq(":", field("type", $.member_type))),
      ),

    // The kind a braced member holds: a type or a function signature,
    // as `type_annotation` writes them, without its absence
    // alternative, which the roster reads as `| None` after the member.
    // A signature keeps its own: `f: Int|None -> Int` takes an argument
    // that may be absent, and `f: Cons -> Real | None` returns one.
    member_type: ($) =>
      choice(
        $.signature_type,
        seq(
          $.fiber_type,
          alias(token(/\|/), "|"),
          field("alternative", $.fiber_type),
          field("arrow", "->"),
          field("result", $.type_annotation),
        ),
        seq(
          $.fiber_type,
          optional(
            seq(field("arrow", "->"), field("result", $.type_annotation)),
          ),
        ),
      ),

    // `protocol Physics = { pressure: Cons -> Real, flux: (Cons, Cons) -> Flux }`
    // and `protocol Riemann = (Cons, Cons) -> Cons` — a name for what
    // a parameter requires of a function, or of a struct that holds
    // functions.
    //
    // **It is an alias, as a named fiber is.** Wherever the name
    // stands, what it names may be written in its place, and the name
    // carries no identity of its own.
    protocol_declaration: ($) =>
      seq(
        "protocol",
        field("name", $.identifier),
        "=",
        field("type", $.type_annotation),
      ),

    component: ($) =>
      seq(field("name", $.identifier), ":", field("type", $.fiber_type)),

    // `A: Real` and `Binary` — one variant of a sum fiber
    // : its name, and the fiber its payload takes where
    // it takes one. **A variant written as a bare name takes no
    // payload**, so `(Binary | Single)` is an enumeration and
    // `(Point | Segment: Real)` mixes the two forms.
    variant: ($) =>
      seq(
        field("name", $.identifier),
        optional(seq(":", field("type", $.fiber_type))),
      ),

    // A fiber type: a name with optional `<…>` arguments, types or
    // widths — `Real`, `Vector<Real, 2>`, `Mat<3, 3>`, a static list
    // kind `[Int; 2]` (`static_list_type`), a type taking the
    // absence alternative, `List<Real|None>`, where a later analysis stage admits
    // an entry that may be absent — or a product's
    // components or a sum's variants stated in the open, either of
    // which stands wherever an alias does.
    // **The name is qualified where a call head's
    // is**, `orbit::Binary` naming a used document's
    // fiber. The lookahead before the components is the
    // interpreter's alone, as `described_head`'s is: a `component`
    // states its own sentence for a missing `:`, and the parenthesized
    // description is one of three readings of a paren, so the sentence
    // waits until the colon says the reading is this one.
    fiber_type: ($) =>
      choice(
        seq(
          "(",
          repeat(choice(",", $._newline)),
          field("variant", $.variant),
          repeat1(seq(alias(token(/\|/), "|"), field("variant", $.variant))),
          repeat(choice(",", $._newline)),
          ")",
        ),
        seq(
          "(",
          repeat(choice(",", $._newline)),
          optional(
            seq(
              field("component", $.component),
              repeat(
                seq(
                  repeat1(choice(",", $._newline)),
                  field("component", $.component),
                ),
              ),
              repeat(choice(",", $._newline)),
            ),
          ),
          ")",
        ),
        field("roster", $.kind_type),
        field("list", $.static_list_type),
        seq(
          field("name", choice($.qualified_identifier, $.identifier)),
          optional(
            seq(
              "<",
              repeat(choice(",", $._newline)),
              optional(
                seq(
                  choice($.type_annotation, $.number),
                  repeat(
                    seq(
                      repeat1(choice(",", $._newline)),
                      choice($.type_annotation, $.number),
                    ),
                  ),
                  repeat(choice(",", $._newline)),
                ),
              ),
              ">",
            ),
          ),
        ),
      ),

    // `[Int; 2]` and `[Int, Real]` — a static list kind:
    // the repeated form states one entry kind and a width — a number, a
    // declaration's width parameter, or `_` for any — and the concrete
    // form one kind per position, at least one, which is sugar for the
    // repeated form where its entries agree. The brackets are positional
    // as a List literal's are, and the length is a fact of the kind.
    static_list_type: ($) =>
      choice(
        seq(
          "[",
          field("item", $.fiber_type),
          ";",
          field("width", choice($.number, $.identifier)),
          "]",
        ),
        seq(
          "[",
          field("item", $.fiber_type),
          repeat(seq(",", field("item", $.fiber_type))),
          "]",
        ),
      ),

    // `name = expr`, and `name: Real = expr` where the binding states
    // the fiber its value takes.
    binding: ($) =>
      seq(
        field("name", $.identifier),
        optional(seq(":", field("type", $.type_annotation))),
        "=",
        field("value", $._expression),
      ),

    // `(D: D) = U`, `[i, j] = s` and `{ rho, vel } = m` — a top-level
    // pattern item: each name the pattern binds is a
    // document name holding that component, exported through a `use`
    // alias as any other document name is, and a field of products
    // binds its component fields. The parenthesized patterns and the
    // braced one open where no other item does. The constructor form
    // `Cons(D, S, tau) = U` is written the way a function definition
    // is, and elaboration tells the two apart by what the head names.
    // A bare run, `a, b = t`, is `[a, b] = t` (T:78); it stands first,
    // so `[a, b], c = t` is one run rather than a bracket missing its
    // `=`, and a top-level comma separates no items.
    pattern_binding: ($) =>
      seq(
        field(
          "pattern",
          choice(
            $.bare_list_pattern,
            $.named_pattern,
            $.list_pattern,
            $.map_pattern,
          ),
        ),
        "=",
        field("value", $._expression),
      ),

    // `name(params) = expr` — a transparent function (A9).
    //
    // The head is spelled exactly as a call is, and an item stands on
    // a bare call too, so the two readings run together
    // until the `=` decides. What carries both that far is
    // `parameter_list` taking the immediate `(` the lexer reads after
    // a head as well as the plain one.
    function_definition: ($) =>
      seq(
        field("name", $.identifier),
        field("parameters", $.parameter_list),
        "=",
        field("body", $._expression),
      ),

    parameter_list: ($) =>
      seq(
        choice(token.immediate("("), "("),
        repeat(choice(",", $._newline)),
        optional(
          seq(
            $.parameter,
            repeat(seq(repeat1(choice(",", $._newline)), $.parameter)),
            repeat(choice(",", $._newline)),
          ),
        ),
        ")",
      ),

    // `xr: Interval`, `at: Real|None`, `Cons(d, s, _)` — a parameter
    // binds a pattern and states an optional type, which stands on the
    // whole slot. That `None` is the one alternative an annotation
    // takes, a later analysis stage states. A positional tuple stands
    // only with the fiber it reads stated after it,
    // `(rho, _, pre): Primitive`.
    parameter: ($) =>
      choice(
        seq(
          field("name", $.site_pattern),
          ":",
          field("type", $.type_annotation),
        ),
        seq(
          field("name", $._pattern),
          optional(
            seq(
              choice(token.immediate(":"), ":"),
              field("type", $.type_annotation),
            ),
          ),
        ),
      ),

    // A type, or a function signature where a type stands. The
    // signature stands first, since a fiber description also opens
    // with a paren and takes `()`. A trailing `->` after a bare type
    // is read so that the missing parentheses are named rather than
    // left to the token after it; where a signature is admitted,
    // source normalization states.
    type_annotation: ($) =>
      choice(
        $.signature_type,
        prec.right(
          0,
          seq(
            $.fiber_type,
            optional(
              seq(alias(token(/\|/), "|"), field("alternative", $.fiber_type)),
            ),
            optional(
              seq(field("arrow", "->"), field("result", $.type_annotation)),
            ),
          ),
        ),
      ),

    // `(Real, Real) -> Real` — the signature of a function a parameter
    // receives: its argument types in parens, any number of them, and
    // its result type.
    signature_type: ($) =>
      seq(
        "(",
        repeat(choice(",", $._newline)),
        optional(
          seq(
            field("argument", $.type_annotation),
            repeat(
              seq(
                repeat1(choice(",", $._newline)),
                field("argument", $.type_annotation),
              ),
            ),
            repeat(choice(",", $._newline)),
          ),
        ),
        ")",
        field("arrow", "->"),
        field("result", $.type_annotation),
      ),

    // `terminal { … }` can bind the terminal size, as in `terminal [cols, rows] { … }`.
    terminal_block: ($) =>
      seq(
        token("terminal"),
        optional(field("size", choice($.identifier, $.list_pattern))),
        field("body", $.body),
      ),

    // `screen size { … }` or `screen [w, h] at t { … }` binds the drawable size and optionally the time.
    screen_block: ($) =>
      seq(
        token("screen"),
        field("size", choice($.identifier, $.list_pattern)),
        optional(seq(token("at"), field("time", $.identifier))),
        field("body", $.screen_body),
      ),

    // A named service declares its channels and handles input.
    // The grammar recognizes the form for editors. Source normalization
    // refuses the declaration as a whole.
    service_block: ($) =>
      seq(
        token("service"),
        field("name", $.identifier),
        "{",
        repeat(choice(",", $._newline)),
        optional(
          seq(
            choice(
              $.service_channel,
              $.private_state,
              $.handle_block,
              $.function_definition,
              $.local,
            ),
            repeat(
              seq(
                repeat1(choice(",", $._newline)),
                choice(
                  $.service_channel,
                  $.private_state,
                  $.handle_block,
                  $.function_definition,
                  $.local,
                ),
              ),
            ),
            repeat(choice(",", $._newline)),
          ),
        ),
        "}",
      ),

    // `request: Query` or `reply: Answer` names a channel's kind.
    service_channel: ($) =>
      seq(
        choice(token("request"), token("reply")),
        ":",
        field("type", $.type_annotation),
      ),

    // Window settings, private State, locals, one optional handler and one optional step precede a final expression.
    screen_body: ($) =>
      seq(
        "{",
        repeat(choice(",", $._newline)),
        optional(
          seq(
            choice(
              $.screen_window,
              $.private_state,
              $.handle_block,
              $.screen_step,
              $.local,
              $.write,
              $._expression,
            ),
            repeat(
              seq(
                repeat1(choice(",", $._newline)),
                choice(
                  $.screen_window,
                  $.private_state,
                  $.handle_block,
                  $.screen_step,
                  $.local,
                  $.write,
                  $._expression,
                ),
              ),
            ),
            repeat(choice(",", $._newline)),
          ),
        ),
        "}",
      ),

    // `window { … }` supplies the screen's window settings.
    screen_window: ($) => seq(token("window"), field("value", $.map)),

    // `state x = e` inside a screen or service.
    private_state: ($) =>
      seq(
        field("kind", "state"),
        field("name", $.identifier),
        optional(seq(":", field("type", $.type_annotation))),
        "=",
        field("value", $._expression),
      ),

    // `handle e { … }` binds one input event.
    handle_block: ($) =>
      seq(
        token("handle"),
        field("event", $.identifier),
        field("body", $.step_body),
      ),

    // `step every dt while active { … }` gives a period and an optional guard.
    screen_step: ($) =>
      seq(
        "step",
        token("every"),
        field("period", $._expression),
        optional(seq("while", field("guard", $._expression))),
        field("body", $.step_body),
      ),

    // `step { p <- e, … }` declares an unconditional update, and
    // `step { match advance(u) { ok(v) { u <- v }, retry { :exit } } }`
    // or `step { if done(u) { :exit } else { u <- advance(u) } }` an
    // update whose chosen arm writes or runs a command.
    step_block: ($) => seq("step", field("body", $.step_body)),

    // `run { :zones size(cons) }` — the configuration a document
    // supplies a run: session commands a fresh or restored run takes
    // as its defaults. Which commands stand here and what they mean,
    // a later analysis stage and the session state.
    run_block: ($) => seq("run", field("body", $.run_body)),

    // A `run` block's braces: commands in source order.
    run_body: ($) =>
      seq(
        "{",
        repeat(choice(",", $._newline)),
        optional(
          seq(
            $.command,
            repeat(seq(repeat1(choice(",", $._newline)), $.command)),
            repeat(choice(",", $._newline)),
          ),
        ),
        "}",
      ),

    // A step or handler holds actions. Source normalization checks
    // which actions the enclosing block admits. A `match` or `if`
    // here decides an update. A pure `match` or `if` stands in a
    // local's or a write's value.
    step_body: ($) =>
      seq(
        "{",
        repeat(choice(",", $._newline)),
        optional(
          seq(
            choice($.local, $.write, $.service_reply, $.step_match, $.step_if),
            repeat(
              seq(
                repeat1(choice(",", $._newline)),
                choice(
                  $.local,
                  $.write,
                  $.service_reply,
                  $.step_match,
                  $.step_if,
                ),
              ),
            ),
            repeat(choice(",", $._newline)),
          ),
        ),
        "}",
      ),

    // `match advance(u, dt) { ok(v) { u <- v }, retry { cfl <- 0.5 } }`
    // — the match that decides an update. Its scrutinee and arm heads
    // are a `match` expression's, and each arm's braces hold the
    // actions the arm takes when selected: locals and writes, or
    // locals and commands. That every variant has an arm, and that no
    // arm both writes and runs a command, a later analysis stage
    // states.
    step_match: ($) =>
      seq(
        "match",
        field("scrutinee", $._expression),
        "{",
        repeat(choice(",", $._newline)),
        optional(
          seq(
            choice(seq($.step_arm, optional($.step_else)), $.step_else),
            repeat(
              seq(
                repeat1(choice(",", $._newline)),
                choice(seq($.step_arm, optional($.step_else)), $.step_else),
              ),
            ),
            repeat(choice(",", $._newline)),
          ),
        ),
        "}",
      ),

    // `if done(u) { :exit } else if stalled(u) { cfl <- 0.5 } else {
    // u <- advance(u) }` chooses the first branch whose condition holds.
    // Its braces hold the same actions as a step `match` arm. `else if` chains without further
    // braces. **The final `else` is required**, so every update takes
    // one branch and none falls through.
    step_if: ($) =>
      seq(
        "if",
        field("condition", $._expression),
        field("body", $.step_actions),
        "else",
        field("alternative", choice($.step_actions, $.step_if)),
      ),

    // `ok(v) { u <- v }` and `retry { :exit }` — one variant's
    // arm of a step match: the head a `match` arm has, and the
    // braced actions it takes when selected.
    step_arm: ($) => seq($._match_arm_head, field("body", $.step_actions)),

    // `else { :exit }` — the step arm taken where no variant's arm stood,
    // as a `match`'s `else` arm is.
    step_else: ($) => seq("else", field("body", $.step_actions)),

    // `reply x` answers a service request.
    service_reply: ($) => seq(token("reply"), field("value", $._expression)),

    // Actions of a selected arm in source order.
    step_actions: ($) =>
      seq(
        "{",
        repeat(choice(",", $._newline)),
        optional(
          seq(
            choice($.local, $.write, $.command, $.service_reply),
            repeat(
              seq(
                repeat1(choice(",", $._newline)),
                choice($.local, $.write, $.command, $.service_reply),
              ),
            ),
            repeat(choice(",", $._newline)),
          ),
        ),
        "}",
      ),

    // `:zones size(u)` and `:exit` — a session command a step arm
    // runs when selected or a `run` block supplies: its name, and the
    // one value it is given. Which commands stand where and what their
    // arguments mean, a later analysis stage and the session state; the
    // names are ordinary words.
    command: ($) =>
      seq(
        ":",
        field("name", $.identifier),
        optional(field("argument", $._expression)),
      ),

    // `fn(x: Real) { gain * x }` — a function expression with the same
    //                  parameters as a named equation and a braced value body.
    function_expression: ($) =>
      seq("fn", field("parameters", $.parameter_list), field("body", $.body)),

    // `texture(|p| color)` or `texture(|p| { local := value
    //  color })` — a
    //                  deferred per-pixel body. `p` is the canvas data-coordinate
    //                  `Vector<Real, 2>`, and the body must return one rank-zero `Color`.
    //                  The binder is local to the body; this form does not make a
    //                  general function value
    texture_expression: ($) =>
      seq(
        "texture",
        token.immediate("("),
        alias(token(/\|/), "|"),
        field("parameter", $.identifier),
        alias(token(/\|/), "|"),
        field(
          "body",
          choice(prec.dynamic(2, $.body), prec.dynamic(1, $._expression)),
        ),
        ")",
      ),

    // the expression, in one table: the primary forms, then every
    // operator with its precedence — tightest last
    _expression: ($) =>
      choice(
        $.function_expression,
        $.texture_expression,
        $.call_expression,
        $.qualified_identifier,
        $.boolean,
        $.none,
        $.template_string,
        $.identifier,
        $.number,
        $.triple_string,
        $.string,
        $.list,
        $.product,
        $.parenthesized_expression,
        $.map,
        $.body,
        $.for_expression,
        $.each_expression,
        $.fold_expression,
        $.conditional_expression,
        $.match_expression,
        $.full_range,
        $.binary_expression,
        $.unary_expression,
        $.periodic_range,
        $.range_to,
        $.range_expression,
        $.range_from,
        $.periodic_expression,
        $.but_expression,
        $.absent_expression,
        $.index_expression,
        $.apply_expression,
        $.component_expression,
      ),

    // `a | b` — the merge: the keyed overlay of two values, the right
    // operand winning at each key. It is the loosest operator, below the
    // range, `??` and `but`, so `u | e but (x: 1.0)` is `u | (e but (x: 1.0))`
    // and `a ?? b | c` is `(a ?? b) | c`. It groups left, and it is a
    // continuation operator, so a line opening with `|` attaches to the line
    // above it. Where a type stands, the bar separates a sum's variants and
    // introduces an annotation's absence alternative instead. A value's
    // parens hold a merge, `(a | b)` and `(x: a | b, y: c)`, unless arguments
    // follow the closing paren, which makes them a described constructor's
    // head, `(A | B)(B)`.
    // the comparisons group left here, and a later analysis stage refuses a chain
    // — `a < b < c` is two comparisons and says so
    // `x ?? y` — the presence default: `x` where it is
    // present, `y` where it is absent. It groups right, so defaults chain,
    // and stands between the comparisons and arithmetic, so `m ?? 0 > 3` is
    // `(m ?? 0) > 3` and `m ?? n + 1` is `m ?? (n + 1)`. The lexer's longest
    // match takes it over the postfix absence mark `?`.
    // `+` and `-` open a line as word operators do: followed by whitespace
    // they continue the line above, so a sum may be written one term to a
    // line; written against its operand, a sign begins a fresh item, so
    // `[1\n -2\n 3]` keeps its three items
    // `a <> b` — the join: the string two strings make and the list two
    // lists make end to end. Keyed values combine with `|`. It stands at `+`'s
    // precedence and groups left, and it is a continuation operator, so a
    // line opening with `<>` attaches to the line above it. The lexer's
    // longest match takes it over `<` followed by `>`, which is no legal
    // sequence.
    // `@` is the action operator: infix at the
    // multiplicative level, left-associative, so `g @ a @ b` is the scalar
    // and `(R1 * R2) @ v` composes then acts
    binary_expression: ($) =>
      choice(
        prec.left(
          1,
          seq(
            field("left", $._expression),
            field("operator", alias(token(/\|/), "|")),
            field("right", $._expression),
          ),
        ),
        prec.left(
          3,
          seq(
            field("left", $._expression),
            field("operator", "or"),
            field("right", $._expression),
          ),
        ),
        prec.left(
          4,
          seq(
            field("left", $._expression),
            field("operator", "and"),
            field("right", $._expression),
          ),
        ),
        prec.left(
          6,
          seq(
            field("left", $._expression),
            field(
              "operator",
              choice(
                alias(token(/==/), "=="),
                alias(token(/!=/), "!="),
                alias(token(/<=/), "<="),
                alias(token(/>=/), ">="),
                alias(token(/</), "<"),
                alias(token(/>/), ">"),
              ),
            ),
            field("right", $._expression),
          ),
        ),
        prec.right(
          7,
          seq(
            field("left", $._expression),
            field("operator", alias(token(/\?\?/), "??")),
            field("right", $._expression),
          ),
        ),
        prec.left(
          8,
          seq(
            field("left", $._expression),
            field("operator", "+"),
            field("right", $._expression),
          ),
        ),
        prec.left(
          8,
          seq(
            field("left", $._expression),
            field("operator", alias(token(/<>/), "<>")),
            field("right", $._expression),
          ),
        ),
        prec.left(
          8,
          seq(
            field("left", $._expression),
            field("operator", "-"),
            field("right", $._expression),
          ),
        ),
        prec.left(
          9,
          seq(
            field("left", $._expression),
            field(
              "operator",
              choice(
                alias(token(/\*/), "*"),
                alias(token(/\/\//), "//"),
                alias(token(/\//), "/"),
                alias(token(/@/), "@"),
              ),
            ),
            field("right", $._expression),
          ),
        ),
        prec.right(
          11,
          seq(
            field("left", $._expression),
            field("operator", alias(token(/\^/), "^")),
            field("right", $._expression),
          ),
        ),
      ),

    // `not`, above the comparisons and below `and`
    // unary `+`, standing wherever unary `-` does, so `+0.5` and `-0.5`
    // read alike. A line opening with `+` and whitespace continues the line
    // above, the continuation token taking it as the binary operator; `+x`
    // written against its operand at a line start is this sign.
    unary_expression: ($) =>
      choice(
        prec.right(
          5,
          seq(field("operator", "not"), field("operand", $._expression)),
        ),
        prec.right(
          10,
          seq(field("operator", "-"), field("operand", $._expression)),
        ),
        prec.right(
          10,
          seq(field("operator", "+"), field("operand", $._expression)),
        ),
      ),

    // `..a..b` — a periodic axis. The bounded range after the leading
    // `..` follows ordinary precedence. For example,
    // `..0..n + 1` wraps `0..(n + 1)` and `for i in ..0..n { i }`
    // leaves the brace for the comprehension body. `a..b periodic` is
    // the equivalent postfix spelling.
    periodic_range: ($) =>
      prec.right(
        3,
        seq(field("operator", ".."), field("axis", $.range_expression)),
      ),

    // `..e` / `..=e` — a range with no start, an ordinary value as any
    // range is: `r = ..e`, `f(..=e)`. Its end reads at the range's own
    // precedence, so `..n - 1` is `..(n - 1)`. Where a bounded range follows
    // the `..`, the whole is the periodic axis `..a..b` instead.
    range_to: ($) =>
      prec.right(
        2,
        seq(field("operator", choice("..=", "..")), field("end", $._expression)),
      ),

    // `a..b` / `a..=b` — looser than every operator but the merge, Rust's
    // own precedence, so `0..n - 1` reads `0..(n - 1)`. It groups left here,
    // and a later analysis stage refuses `a..b..c`: a range states two endpoints.
    // An end reads no brace, which is a header's body after `for i in 3..`.
    // The end stands on the operator's line: `0..` is complete as the open
    // range, so a newline after the operator ends it.
    range_expression: ($) =>
      prec.left(
        2,
        seq(
          field("left", $._expression),
          field("operator", choice("..=", "..")),
          field("right", $._expression),
        ),
      ),

    // `s..` — a range with no end, where no end follows the operator
    // : the range above takes one where it can. A newline after the
    // operator ends it, so `r = 0..` is complete.
    range_from: ($) =>
      prec.left(
        2,
        seq(
          field("start", $._expression),
          field("operator", choice("..=", "..")),
          $._no_operand,
        ),
      ),

    // `0..n periodic` — the other spelling of the periodic axis `..0..n`,
    // still accepted. It stands on a range and nowhere else, so it reads at
    // the range's own precedence and a later analysis stage refuses it on
    // anything but a range: the word states an axis of a box, and a box's
    // axis is a range.
    periodic_expression: ($) =>
      prec.left(2, seq(field("axis", $._expression), "periodic")),

    // `base but override` replaces the named components of a product. Updates group left.
    but_expression: ($) =>
      prec.left(
        12,
        seq(
          field("target", $._expression),
          "but",
          field("override", $._expression),
        ),
      ),

    // `f(x?, y)` — the argument mark: a postfix `?` says
    // the slot it stands on licenses absence. It rides the postfix chain,
    // so a call result marks too — `points(vec(x, y)?)`.
    absent_expression: ($) =>
      prec.left(14, seq(field("value", $._expression), "?")),

    index_expression: ($) =>
      prec.left(
        14,
        seq(field("target", $._expression), field("index", $.subscript)),
      ),

    // `scale(2.0)(x)` and `(if c { f } else { g })(x)` — an expression that
    // gives a function, applied. It stands on a call, on a parenthesized
    // expression and on another application, so applications chain left. The
    // argument paren is immediate, as a named call's is, so `(f) (x)` stays two
    // values. A description in head position is still a constructor,
    // `(A | B)(B)`, and a product value is not applied.
    apply_expression: ($) =>
      prec.left(
        14,
        seq(
          field(
            "head",
            choice(
              $.call_expression,
              $.parenthesized_expression,
              $.apply_expression,
            ),
          ),
          field("arguments", $.argument_list),
        ),
      ),

    // `S of u`, `0 of v`, `a of c`, `(i, j) of m` — the component read
    // . It stands above every arithmetic and
    // comparison operator and above unary minus, so `0 of v + 1` adds one
    // to the component and `-0 of v` negates it, and its operand is a
    // postfix-level expression, so `0 of f(x)` and `0 of v[s]` read as
    // written. It groups right, so `0 of S of u` reads the product's
    // component and then that value's.
    component_expression: ($) =>
      prec.right(
        13,
        seq(field("key", $.component_key), "of", field("value", $._expression)),
      ),

    // a call's head is a function's name, and a used document's name is
    // reached through its namespace; any other expression that gives a
    // function is applied by `apply_expression`. Primes ride the head —
    // `f'(x)`, the univariate derivative at the prime count's order
    // — and a primed head is a call, so the parens
    // follow it. **The paren follows the head immediately**, as the
    // subscript's bracket follows its target: `f(x)` is a call and
    // `f (x)` is the name `f` beside a parenthesized value, which is
    // what lets a header's collection stand beside a bare body. A
    // parenthesized fiber description heads a call too,
    // `(D: Real, E: Real)(1, 0)`, which is the anonymous spelling of a
    // declared product's constructor:
    // in head position the parens can hold nothing else, since neither
    // a product value nor a grouping takes arguments.
    call_expression: ($) =>
      prec(
        2,
        choice(
          prec.dynamic(
            3,
            seq(
              field("function", choice($.qualified_identifier, $.identifier)),
              field("variants", $.variant_arguments),
            ),
          ),
          prec.dynamic(
            3,
            seq(
              field("described", $.described_head),
              field("variants", $.variant_arguments),
            ),
          ),
          seq(
            field("function", choice($.qualified_identifier, $.identifier)),
            field("primes", $.primes),
            field("arguments", $.argument_list),
          ),
          seq(
            field("function", choice($.qualified_identifier, $.identifier)),
            field("arguments", $.argument_list),
          ),
          seq(
            field("function", "periodic"),
            field("arguments", $.argument_list),
          ),
          prec.dynamic(
            2,
            seq(
              field("described", $.described_head),
              field("arguments", $.argument_list),
            ),
          ),
        ),
      ),

    // `(D: Real, E: Real)` standing where a constructor's name stands —
    // in `(D: Real, E: Real)(1, 0)` and in the pattern
    // `(D: Real, E: Real)(D, E) := u`. The description names the
    // same fiber as its alias, written where no `fiber`
    // item declares one, and each component states the fiber that
    // component takes. The lookahead is the
    // interpreter's alone — a `component` states its own sentence for a
    // missing `:`, and that sentence belongs to the declaration rather
    // than to a paren the parser is still choosing between three
    // readings of; tree-sitter, which is GLR, prints without it. A
    // sum's variants stand here too, `(A: Real | B: Real)(A: 1.0)`
    // .
    described_head: ($) =>
      choice(
        seq(
          "(",
          repeat(choice(",", $._newline)),
          field("variant", $.variant),
          repeat1(seq(alias(token(/\|/), "|"), field("variant", $.variant))),
          repeat(choice(",", $._newline)),
          ")",
        ),
        seq(
          "(",
          repeat(choice(",", $._newline)),
          field("component", $.component),
          repeat(
            seq(
              repeat1(choice(",", $._newline)),
              field("component", $.component),
            ),
          ),
          repeat(choice(",", $._newline)),
          ")",
        ),
      ),

    // `(A: 1.0)` — the argument a sum fiber's constructor takes
    // : the variant it names and the payload it holds.
    // The rule takes a run of them so that a call naming none or
    // several is refused at elaboration, against the roster the
    // declaration states, rather than by the parser.
    variant_arguments: ($) =>
      seq(
        token.immediate("("),
        repeat(choice(",", $._newline)),
        $.variant_argument,
        repeat(seq(repeat1(choice(",", $._newline)), $.variant_argument)),
        repeat(choice(",", $._newline)),
        ")",
      ),

    // `A: 1.0` selects a Sum variant and supplies its payload.
    // The colon must follow the name immediately.
    variant_argument: ($) =>
      seq(
        field("name", $.identifier),
        token.immediate(":"),
        field("value", $._expression),
      ),

    primes: (_) => token.immediate(/'+/),

    // Positional arguments follow the head immediately. A leading run
    // of colons marks the derivative order of a slot.
    argument_list: ($) =>
      seq(
        token.immediate("("),
        repeat(choice(",", $._newline)),
        optional(
          seq(
            choice(seq(field("mark", $.mark), $._expression), $._expression),
            repeat(
              seq(
                repeat1(choice(",", $._newline)),
                choice(seq(field("mark", $.mark), $._expression), $._expression),
              ),
            ),
            repeat(choice(",", $._newline)),
          ),
        ),
        ")",
      ),

    mark: (_) => /:+/,

    // immediate `[`: `wave[i]` indexes, and a `[` after a space or on a
    // fresh line opens a row. Axis selectors are comma-separated.
    subscript: ($) =>
      seq(token.immediate("["), $.selector, repeat(seq(",", $.selector)), "]"),

    // One axis selector: an ordinary expression — an
    // Int global index or a range restriction — or an open
    // range, where the target's own box bounds the missing end:
    // `a[4..]`, `a[..10]`, `a[..=10]`, `a[..]`.
    selector: ($) => choice($.open_range, $._expression),

    // `..` — the range with neither end, an ordinary value: `r = ..`,
    // `f(..)`. It stands where no end follows; `..e` takes one.
    full_range: ($) => seq(field("operator", ".."), $._no_operand),

    // An axis open at one end or both, as a List or box entry or a
    // subscript's selector, where the target's own box bounds the
    // missing end. Elsewhere the same ranges are ordinary values
    // through `range_to`, `range_from` and `full_range`. `..=` with no
    // end has nothing to reach, which a later analysis stage says.
    open_range: ($) =>
      choice(
        prec.dynamic(
          1,
          prec.right(
            2,
            seq(
              field("operator", choice("..=", "..")),
              choice(field("end", $._expression), $._no_operand),
            ),
          ),
        ),
        prec(
          -1,
          seq(
            field("start", $._expression),
            field("operator", choice("..=", "..")),
            $._no_operand,
          ),
        ),
      ),

    // `reduce s := s0 for x in seq { body }` computes the next
    // accumulator from each element. The source AST rejects `fold`
    // and guards.
    fold_expression: ($) =>
      prec.dynamic(
        1,
        seq(
          field("keyword", choice("fold", "reduce")),
          field("accumulator", $.identifier),
          ":=",
          field("seed", $._expression),
          optional(
            seq(
              "for",
              field("element", $.binder_list),
              "in",
              field("driver", choice($.open_range, $._expression)),
            ),
          ),
          optional(seq("while", field("guard", $._expression))),
          field("body", $.body),
        ),
      ),

    // `if c { a } else { b }` — the conditional, a member of the header
    // family beside `match` and `for`. Each branch
    // is a braced body, holding `:=` locals beside
    // its one result, and its brace stands on the line the condition
    // or the `else` ends. `else if` chains without further braces,
    // `if a { x } else if b { y } else { z }`. Without the `else` clause
    // a later analysis stage supplies `none` for the alternative.
    //
    // The braces make the form whole, as a `match` is: it is a primary
    // expression, so `if c { a } else { b } + 1` adds one to the
    // conditional, and no `else` is left for an inner `if` to take.
    // `else` is a continuation word, so it may open a line of its
    // own after the consequence's closing brace.
    conditional_expression: ($) =>
      seq(
        "if",
        field("condition", $._expression),
        field("consequence", $.body),
        optional(
          seq(
            "else",
            field("alternative", choice($.body, $.conditional_expression)),
          ),
        ),
      ),

    // `match s { A(x) { x }, B(v) { norm(v) } }` — the sum fiber's
    // reader, the header family's member beside `if` and `for`.
    // The arms follow the scrutinee and separate one per
    // line or by commas. A trailing `else` arm stands where no
    // variant's arm did; that every variant has an arm or an `else`
    // stands, elaboration states against the declared roster.
    match_expression: ($) =>
      prec.dynamic(
        1,
        seq(
          "match",
          field("scrutinee", $._expression),
          "{",
          repeat(choice(",", $._newline)),
          optional(
            seq(
              choice(seq($.match_arm, optional($.else_arm)), $.else_arm),
              repeat(
                seq(
                  repeat1(choice(",", $._newline)),
                  choice(seq($.match_arm, optional($.else_arm)), $.else_arm),
                ),
              ),
              repeat(choice(",", $._newline)),
            ),
          ),
          "}",
        ),
      ),

    // `A(x) { x }` or `(x: Real) { x }` — a match arm head followed
    // by an ordinary braced body with locals and one result.
    match_arm: ($) => seq($._match_arm_head, field("body", $.body)),

    // `A(x)`, `B(X: x, Y: y)`, `Unit` or `(x: Real)` — the head
    // of an expression or step match arm. A named head gives the
    // variant name and an optional payload pattern. `B(X: x, Y: y)`
    // is shorthand for `B((X: x, Y: y))`. A payload-kind head gives
    // an ordinary kind annotation on a name or `_` for the whole
    // payload. A bare variant is selected by name or covered by
    // `else`. Elaboration checks each head against the Sum.
    _match_arm_head: ($) =>
      choice(
        seq(
          field("variant", $.identifier),
          optional(
            seq(
              "(",
              choice(
                seq(
                  repeat(choice(",", $._newline)),
                  $.named_sub_pattern,
                  repeat(
                    seq(repeat1(choice(",", $._newline)), $.named_sub_pattern),
                  ),
                  repeat(choice(",", $._newline)),
                ),
                field("pattern", $._pattern),
              ),
              ")",
            ),
          ),
        ),
        seq(
          "(",
          field("binding", $.identifier),
          ":",
          field("type", $.type_annotation),
          ")",
        ),
      ),

    // `else { e }` — the arm a `match` takes where no variant's arm
    // stood. One of these stands in place of the arms the
    // roster is missing. Its `else` is the continuation word, so an
    // `else` arm opening a line follows the arm above it whether or not
    // a comma ends that arm, and on one line it may follow an arm's
    // closing brace directly, as a conditional's `else` does.
    else_arm: ($) => seq("else", field("body", $.body)),

    // `for [i, j] in space { body }` and `for I in space body` — the
    // comprehension, a member of the header family.
    // A bare body cannot begin with `(`, `[` or a continuation operator.
    for_expression: ($) =>
      seq(
        "for",
        field("binders", $.binder_list),
        "in",
        field("space", choice($.open_range, $._expression)),
        choice(
          prec.dynamic(2, field("body", $.body)),
          prec.dynamic(1, seq($._bare_operand, field("body", $._expression))),
        ),
      ),

    // `each x in xs { body }` and `each x in xs body` — the List
    // comprehension, `for`'s sibling: it walks a
    // List, a Map, a range or a box of any rank and builds a `List` of
    // the body's results
    // where `for` builds a located field. The header shape is `for`'s
    // clause for clause.
    each_expression: ($) =>
      seq(
        "each",
        field("binders", $.binder_list),
        "in",
        field("collection", choice($.open_range, $._expression)),
        choice(
          prec.dynamic(2, field("body", $.body)),
          prec.dynamic(1, seq($._bare_operand, field("body", $._expression))),
        ),
      ),

    // a header's binder is one pattern: a
    // name takes the element whole, a bracket destructures — the site of
    // a box one name per axis, or a lockstep's collections one pattern
    // apiece, which a later analysis stage tells apart by the collection — and a
    // constructor pattern reads components. Two or more patterns written
    // with commas and no bracket are the bracket's pattern
    // (`bare_list_pattern`): `for i, j in [.., ..]` is `for [i, j] in`.
    binder_list: ($) => choice($.bare_list_pattern, $._pattern),

    // A pattern — what stands wherever a name is bound: a
    // local, a `for` binder, a parameter and a
    // top-level item. A name binds the value whole, `_` binds nothing,
    // `[i, j]` reads a static list's positions,
    // `Cons(d, s, tau)` reads a declared product's components in the
    // declared order, `(at: p)` reads components by name
    // , and `{ rho, vel }` reads a Map's entries by
    // key. Every sub-pattern position takes any pattern, so the form
    // nests. The named parens begin the way an expression does, and
    // the token after the first name decides; the braced form begins
    // the way a Map literal does, and the `:=` after it decides. A
    // positional tuple, `(rho, _, pre)`, stands only at a parameter or
    // a local stating the fiber it reads.
    _pattern: ($) =>
      choice(
        $.constructor_pattern,
        $.named_pattern,
        $.list_pattern,
        $.map_pattern,
        $.identifier,
      ),

    // `[i, j]`, `[[i, j], t]` — a static list destructured, one
    // sub-pattern per position: the List literal read
    // backwards. The length is the right side's kind's, so a list of no
    // known length refuses at check time. A position is a pattern again,
    // so a bracket nests in a bracket.
    list_pattern: ($) =>
      seq(
        "[",
        repeat(choice(",", $._newline)),
        $._pattern,
        repeat(seq(repeat1(choice(",", $._newline)), $._pattern)),
        repeat(choice(",", $._newline)),
        "]",
      ),

    // `i, j` and `a, [b, c]` — a static list destructured with no
    // bracket, exactly `[i, j]`, wherever a whole binder stands: a
    // comprehension's header, a local before its `:=` and a top-level
    // pattern item before its `=`. It takes two
    // positions or more, so one name stays a name. Inside a brace a
    // run of names followed by `:=` is this pattern rather than an item
    // and a local, `{ a, b := t … }` binding both; a position is a
    // pattern again and nests with a bracket. Tree-sitter reads the
    // brace's other reading, an item and then a local, beside it, and
    // the dynamic precedence keeps this one, as the interpreter's
    // order does.
    bare_list_pattern: ($) =>
      prec.dynamic(1, seq($._pattern, repeat1(seq(",", $._pattern)))),

    // `Cons(d, vec(sx, sy), _)` — the components of `vec` or of a
    // declared product fiber, positional in the declared order, one
    // sub-pattern each. It mirrors the constructor literal
    // , and the arity is checked against the
    // declaration at elaboration. A fiber description heads it too,
    // `(D: Real, E: Real)(D, E) := u`, which states the fiber the
    // value takes and reads its components. The paren
    // follows the head immediately, as the constructor literal's does.
    constructor_pattern: ($) =>
      choice(
        seq(
          field("head", $.identifier),
          token.immediate("("),
          repeat(choice(",", $._newline)),
          $._pattern,
          repeat(seq(repeat1(choice(",", $._newline)), $._pattern)),
          repeat(choice(",", $._newline)),
          ")",
        ),
        prec.dynamic(
          2,
          seq(
            field("described", $.described_head),
            token.immediate("("),
            repeat(choice(",", $._newline)),
            $._pattern,
            repeat(seq(repeat1(choice(",", $._newline)), $._pattern)),
            repeat(choice(",", $._newline)),
            ")",
          ),
        ),
      ),

    // `(mass: m, energy: e)` and `(0: x, 2: z)` select components
    // by name or position in any order.
    named_pattern: ($) =>
      seq(
        "(",
        repeat(choice(",", $._newline)),
        $.named_sub_pattern,
        repeat(seq(repeat1(choice(",", $._newline)), $.named_sub_pattern)),
        repeat(choice(",", $._newline)),
        ")",
      ),

    named_sub_pattern: ($) =>
      seq(
        field("name", choice($.identifier, $.number)),
        ":",
        field("pattern", $._pattern),
      ),

    // `{ rho, vel }`, `{ rho: r }`, `{ pos: (x, y) }` — a Map's entries
    // by key: the Map literal read backwards, with the binder
    // where the literal puts the value. A bare name is the key and the
    // binder at once, renaming puts a sub-pattern after the colon as a
    // named-parens pattern does, and the sub-pattern nests. A key
    // stands twice refuses, and each key is the subscript that reads
    // it.
    map_pattern: ($) =>
      seq(
        "{",
        repeat(choice(",", $._newline)),
        $.map_sub_pattern,
        repeat(seq(repeat1(choice(",", $._newline)), $.map_sub_pattern)),
        repeat(choice(",", $._newline)),
        "}",
      ),

    map_sub_pattern: ($) =>
      choice(
        seq(
          field("key", $.identifier),
          alias(token(/:/), ":"),
          field("pattern", $._pattern),
        ),
        field("key", $.identifier),
      ),

    // `(rho, _, pre): Primitive` — a positional tuple, one sub-pattern
    // per component of the fiber the binding site states after it, in
    // declared order, a nested tuple reading a
    // component's own components, `(d, (sx, _), _): Cons`. A site is a
    // static list and destructures with a bracket, `[i, j]`
    // .
    site_pattern: ($) =>
      seq(
        "(",
        choice($.site_pattern, $._pattern),
        repeat(seq(",", choice($.site_pattern, $._pattern))),
        ")",
      ),

    // The key of a component read: a name for a
    // declared product fiber's component and for a `Color`'s channel,
    // an integer for a `vec` or a `Complex`, and a
    // parenthesized pair for a `Mat` or a `Metric`. Nothing else
    // stands before `of`, so the key is read at elaboration rather
    // than computed.
    component_key: ($) =>
      choice(
        $.identifier,
        $.number,
        seq("(", $.number, repeat1(seq(",", $.number)), ")"),
      ),

    // `(0, 1)` — a `Mat`'s or a `Metric`'s entry named by its row and
    // column, where a product's component key stands.
    position_pair: ($) => seq("(", $.number, repeat1(seq(",", $.number)), ")"),

    // `(D: 1.0, S: vec(0.3, 0.4), tau: 2.5)` — a product fiber's value
    // stated component by component, and the override
    // a `but` takes, one component included. A component
    // key and its colon tell it from grouping parens, which hold a bare
    // expression. An integer key names
    // a component by position, so `v but (0: e)` updates a `vec`
    // .
    product: ($) =>
      seq(
        "(",
        repeat(choice(",", $._newline)),
        $.product_component,
        repeat(seq(repeat1(choice(",", $._newline)), $.product_component)),
        repeat(choice(",", $._newline)),
        ")",
      ),

    // A component by name or position. A pair of positions names
    // a matrix entry, as in `m but ((0, 1): 1.0)`.
    product_component: ($) =>
      prec(
        15,
        seq(
          field("name", choice($.identifier, $.number, $.position_pair)),
          ":",
          field("value", $._expression),
        ),
      ),

    // parens group one expression
    parenthesized_expression: ($) =>
      seq(
        "(",
        repeat(choice(",", $._newline)),
        $._expression,
        repeat(choice(",", $._newline)),
        ")",
      ),

    // a List literal, and the box literal a header walks: an entry may
    // be an open range, as in `[.., 0..n]`
    list: ($) =>
      seq(
        "[",
        repeat(choice(",", $._newline)),
        optional(
          seq(
            choice($.open_range, $._expression),
            repeat(
              seq(
                repeat1(choice(",", $._newline)),
                choice($.open_range, $._expression),
              ),
            ),
            repeat(choice(",", $._newline)),
          ),
        ),
        "]",
      ),

    // `{ name: v, expression => w }` — a brace literal with static
    // names and computed keys in source order. An empty brace is
    // a literal rather than a body.
    map: ($) =>
      prec(
        1,
        seq(
          "{",
          repeat(choice(",", $._newline)),
          optional(
            seq(
              $.map_entry,
              repeat(seq(repeat1(choice(",", $._newline)), $.map_entry)),
              repeat(choice(",", $._newline)),
            ),
          ),
          "}",
        ),
      ),

    // A literal entry has a static name (`name: v`) or a computed
    // key (`expression => v`).
    map_entry: ($) =>
      prec.dynamic(
        2,
        choice(
          seq(
            field("key", $.identifier),
            field("separator", alias(token(/:/), ":")),
            field("value", $._expression),
          ),
          seq(
            field("key", $._expression),
            field("separator", alias(token(/=>/), "=>")),
            field("value", $._expression),
          ),
        ),
      ),

    // A value body holds locals and one result. Recognize `p <- e`
    // for rejection so it cannot become the comparison `p < -e`.
    body: ($) =>
      seq(
        "{",
        repeat(choice(",", $._newline)),
        optional(
          seq(
            choice($.local, $.write, $._expression),
            repeat(
              seq(
                repeat1(choice(",", $._newline)),
                choice($.local, $.write, $._expression),
              ),
            ),
            repeat(choice(",", $._newline)),
          ),
        ),
        "}",
      ),

    // A local binds a pattern with `:=`. A name can have a stated
    // kind, as in `c: Real := 2`.
    local: ($) =>
      seq(
        choice(
          seq(
            field("pattern", $.site_pattern),
            alias(token(/:/), ":"),
            field("type", $.type_annotation),
          ),
          field("pattern", $.bare_list_pattern),
          seq(
            field("pattern", $._pattern),
            optional(
              seq(alias(token(/:/), ":"), field("type", $.type_annotation)),
            ),
          ),
        ),
        ":=",
        field("value", $._expression),
      ),

    // `p <- e` — this port takes that expression's value, one batch.
    // A write names a whole State.
    write: ($) =>
      seq(field("target", $.identifier), "<-", field("value", $._expression)),

    // `fig::panel` — one qualified identifier reaching into a
    // namespace: a used document's, or one the language
    // knows. `::` is the namespace separator everywhere, and it is the
    // only one; a component is read by its key with `of`. The
    // lowering joins the segments into one name and elaboration reads
    // it by what the head names.
    qualified_identifier: ($) =>
      seq(
        field("namespace", $.identifier),
        repeat1(seq("::", field("name", $.identifier))),
      ),

    // `f"e = {e:.3} deg"` and `f"""…"""` — the tagged literal, whose
    // holes hold expressions. The `f` stands against the
    // opening quote and tags it, so an untagged literal keeps every
    // meaning it has, braces included. A chunk is the text between the
    // holes; `{{` and `}}` spell a brace; an escape is read as the
    // quoted literal's is, and the triple-quoted form takes its holes
    // with the raw form's other rules. A hole holds any expression of
    // the language, resolved in the enclosing scope as any
    // subexpression is, and states an optional format after `:`.
    //
    // The literal desugars to the join before any node exists, so the
    // graph holds what the operator spelling holds.
    template_string: ($) =>
      choice(
        seq(
          alias(token(/f"""/), "f\"\"\""),
          repeat(
            choice($.raw_chunk, $.raw_quote, $.brace_escape, $.substitution),
          ),
          token.immediate("\"\"\""),
        ),
        seq(
          alias(token(/f"/), "f\""),
          repeat(choice($.chunk, $.escape, $.substitution)),
          token.immediate("\""),
        ),
      ),

    // the text between a quoted tagged literal's holes: everything but
    // the delimiter, the braces a hole and its escape are spelled
    // with, a backslash and a newline
    chunk: (_) => token.immediate(/[^"{}\\\n]+/),

    // the same, inside `f"""…"""`: a backslash and a newline stand
    // for themselves, as in the untagged raw literal, and so does a
    // quotation mark where three do not close the literal; the text
    // reaches the value as written
    raw_chunk: (_) => token.immediate(/(([^"{}]|"[^"{}]|""[^"{}]))+/),

    // `"` or `""` inside `f"""…"""` where a brace follows — raw text
    // that a raw chunk, whose quotes take a following character, cannot
    // end with. Three quotation marks close the literal instead.
    raw_quote: (_) => token.immediate(/""|"/),

    // `{{` and `}}` inside `f"""…"""` — a brace written as two, since a
    // single brace opens a hole; the raw form has no backslash escape.
    brace_escape: (_) => token.immediate(/\{\{|\}\}/),

    // `
    // `, `\"`, `{{` and `}}` — one character written as two inside
    // `f"…"`. The backslash escapes are the quoted literal's
    // and the doubled braces are the tagged literal's own,
    // since a single brace opens a hole.
    escape: (_) => token.immediate(/\\.|\{\{|\}\}/),

    // `{e}` and `{e:.3}` are template holes with an optional format.
    substitution: ($) =>
      seq(
        token.immediate("{"),
        field("expr", $._expression),
        optional(field("spec", $.format_spec)),
        "}",
      ),

    // The optional format follows the expression immediately.
    // Analysis checks the requested precision and notation.
    format_spec: (_) => token.immediate(/:[._A-Za-z0-9]+/),

    _word: (_) => /[_A-Za-z][_A-Za-z0-9]*/,

    // Contextual keywords are ordinary names elsewhere.
    identifier: ($) =>
      choice(
        $._word,
        token("data"),
        token("screen"),
        token("service"),
        token("request"),
        token("reply"),
        token("terminal"),
        token("at"),
        token("window"),
        token("handle"),
        token("every"),
      ),

    // the fractional part takes at least one digit, so the dots of
    // `0..10` belong to the range and not to the number; `1.0` is the
    // spelling of one as a Real, and `1.` is not a literal
    number: (_) =>
      token(
        seq(
          /[0-9][_0-9]*/,
          optional(/\.[0-9][_0-9]*/),
          optional(/[eE][+\-]?[0-9]+/),
        ),
      ),

    string: (_) => token(seq("\"", repeat(choice(/[^"\\\n]/, /\\./)), "\"")),

    // `"""…"""` — the multi-line literal. Three quotes win
    // over two by the lexer's longest match, so `""` keeps its meaning.
    // The contents are raw, and the content token states exactly the
    // scan: everything up to the first `"""`. Its own node carries the
    // prose, which is what `injections.scm` renders as markdown.
    triple_string: ($) =>
      seq(
        "\"\"\"",
        optional(field("text", $.triple_string_content)),
        token.immediate("\"\"\""),
      ),

    triple_string_content: (_) => token.immediate(/(([^"]|"[^"]|""[^"]))+/),

    boolean: (_) => choice("true", "false"),

    // `none` is the sole value of None.
    none: (_) => "none",
  },
});
