---
id: ast-interface
title: Workload source AST interface
kind: design
status: accepted
implementation: implemented
topics: [syntax, interface, frontend]
---

# Workload source AST interface

`cartan-syntax` owns parsing and syntax-form validation for the five current
numerical workloads and the owner-authorized import and configurable source subsets. An abstract syntax tree (AST) represents written constructs
independently of concrete grammar production names. The component agents agreed
this interface under owner-authorized parser-transfer work; the supervisor
confirmed the scoped form rules on 2026-10-23. The owner authorizes the local Git
dependency delivery described below.
The existing [CST interface](component.md) remains available for editor tooling
and broader grammar inspection.

## Boundary

Syntax owns source parsing, normalization, source locations and syntax-form
errors. The [compiler](../../cartan-compiler/docs/design.md) owns name resolution,
type checking, configurable semantics, overload selection, domain interpretation
and computational graph construction under the workspace's
[language scope](../../cartan/docs/records/language-scope.md). Retained configurable
syntax does not imply runtime function values, returned functions or dynamic
callees. Syntax normalizes function-signature parameter annotations without
selecting overloads or binding static function arguments.

The compiler consumes this AST; the application also consumes syntax facts
through this library. Parsing and normalization do not choose an execution
plan. The AST contains no inferred types, selected update target, resource
references or chosen computational units. It preserves imports, declarations,
and any number of update blocks in source order. Semantic eligibility belongs
to the compiler.

## Entry points and data

`ast::parse_document(&str) -> Result<ast::Document, Vec<ast::Error>>` and
`ast::parse_expression(&str) -> Result<ast::Expr, Vec<ast::Error>>`.
Both use the existing grammar parser and then normalize its CST; there is no
second lexer or expression parser. Any error prevents AST construction: there
is no partial AST. A document's errors are all of its grammar diagnostics, one
for each item the grammar could not read, and the first form error of each item
it could, in source order. A consumer wanting the well-formed items of a partly
bad document, such as an editor, reads the CST, where each failed item is one
`ERROR` node and every other item is built.
Text nesting deeper than `MAX_DEPTH` is the grammar diagnostic
`DiagnosticKind::TooDeep` under the [CST interface's](component.md#diagnostics)
nesting limit, so an AST is never deeper than that and a consumer's recursive
walk of one is bounded by it.
The document owns its source text and ordered items. Expressions and all
declarations, patterns, names and annotations retain half-open UTF-8 byte spans
in the supplied source. Numeric literals retain their spelling; machine number
conversion and range restrictions belong to the consumer.

The [public Rust types](../src/ast.rs) are authoritative for fields and variants.
`Expr`, `Item` and `Pattern` carry `kind` and `span`; names carry text and a span.
The source constructs are:

| Area | Supported source representation |
| --- | --- |
| Items | Imports, ordinary and `param` bindings, `state` declarations with an optional default and their lock clauses, fiber declarations, `kind` declarations of structs and braced Sums, function equations, `step` update blocks, and `init` and `run` blocks; documentation strings on the document and on declarations. |
| Functions | Named equations and `fn` expressions share ordered parameters with patterns and optional value or function-signature annotations. |
| Fibers | Name and ordered named components with annotations; field kinds determine algebra, in the compiler. |
| Annotations | Local or qualified named types, generic applications, inline struct, braced Sum, product and sum types and fixed positional tuple annotations, preserving names and numeric arguments such as `Array<Primitive, 1>` without interpreting rank. |
| Patterns | Name, wildcard, list, positional site pattern with its enclosing annotation retained, constructor, named components and brace entries, all nesting. |
| Expressions | Literal number/boolean/string, tagged template, local/qualified name, unary/binary operation, conditional, local/qualified call, indexing, `of` component read, product value, `but` update, `none`, presence default `??`, absence mark `?`, list, named map, map join, merge, applied expression, configurable constructor/application, range, `periodic`, body, `for` and value-producing `each` comprehensions, and `reduce`. |
| Body | `BodyItem::Local` and `BodyItem::Result` entries in source order, with exactly one result. The result can appear anywhere in the body. |
| Update block | `ItemKind::Step` for `step { ... }` with the braced body span: ordered writes, or locals and one step `match` whose arms hold writes, locals and commands, preserving names, values, patterns and spans. |

Operators use enums, while names and number spellings remain strings.
Indexing retains its source expression and index expressions. A list of periodic
ranges remains a list containing periodic range expressions; recognizing a
domain belongs to analysis.

Under the workspace [domains and reads](../../cartan/docs/records/array-fibers.md#domains-and-reads)
record, ranges are ordinary values. `s..e`, `s..=e`, `s..`, `..e`, `..=e` and
`..` are each `ExprKind::Range { start, end, inclusive }` wherever an expression
stands, including bindings, arguments, conditional branches, box literals and
subscripts. The range binds more loosely than every other operator, so
`0..n - 1` and `s.. - 1` take the whole operand on each side, and a newline after
the operator ends an open range. A line opening with `..` begins a new item.
`..=` with no end is a grammar error outside List entries and subscripts, where
analysis refuses it.

A periodic axis is written `..a..b`: a leading `..` before a bounded range
`a..b` or `a..=b`, whose bounds read as they do without it, so `..0..n + 1`
wraps `0..(n + 1)`. It stands wherever a range does, including in
`for i in ..0..n { i }` and `[..0..ny, 0..nx]`. `a..b periodic` is the equivalent
postfix spelling. Both normalize to `ExprKind::Periodic` around the
`ExprKind::Range`, with the periodic expression's span covering the whole
spelling. `..a..`, `..=a..b` and `..a..b..c` are range chains, and `..a..b periodic`
is refused as periodic twice.

A write `u <- e` names a whole State: `Write` has its target, value and span.
Comprehensions retain their pattern, collection and
body. Reductions retain accumulator, seed, driver pattern, collection and body.
Support beyond the listed forms and interfaces below is not implied.

A `param` declaration is a `Binding` of kind `Parameter`, and a binding
always holds its value. A `state` declaration is
`ItemKind::State(StateDeclaration { name, annotation, default, lock })`: it
states a type, a default or both, `state iter: Int = 0`,
`state cons: Array<Conserved, 1>` or `state t = 0.5`. One stating neither is the
grammar diagnostic `Rule::PortValue`, as a Param without its value is. A State
declared without a default has its initial value written in an
[`init` block](#init-and-run-blocks); that a default is closed, and that each
State has exactly one initial value, analysis checks.

The lock clause written after a `state` declaration,
`state cons = initial (locked when running)` or
`state held: Real (locked when running)`, is
`StateDeclaration.lock: Some(Lock { condition, span })`: the condition is an
ordinary expression with its own span, normalized and refused like any other,
and the clause span covers the parentheses. The grammar admits at most one
clause, on a `state` declaration only, always with `when` and a condition;
`(locked)` and `(locked when)` are the grammar diagnostic `Rule::LockCondition`.
The clause may break anywhere inside its parentheses, but its `(` stands on the
declaration's line: a line opening with `(` begins a new item, since a
parenthesis can begin an expression. A Param and an ordinary binding have no
lock. Syntax states no locking semantics: what a lock forbids belongs to
analysis.

## Imports and qualified names

Import normalization, authorized by the owner, adds no grammar change. `Use` contains `source: UseSource`, optional
`selection: ImportSelection` and optional `alias: Name`. `UseSource::Namespace`
carries a written bare `Name`; `UseSource::File` carries `PathLiteral` with the raw
quoted spelling, decoded string and full quoted-literal span. `alias` records only
an explicitly written alias, never a synthesized file-stem binding. The item span
covers the complete declaration.

A selection is absent for `use ns` or `use "file.cart"`, distinct from `::*`.
`ImportSelection.span` covers `::` through the star, single name or braced list,
including intervening whitespace. `Imports::All` also carries the star's span;
`Imports::Names` carries each selected name and its span. `::name` and `::{name}`
normalize to the same name-list shape; their selector spans preserve the written
form. Explicit aliases retain their identifier spans. Syntax neither checks
whether a namespace exists nor reads the referenced file.

Quoted path decoding maps backslash followed by `n` to newline and by `t` to tab.
For any other escaped character it removes the backslash and retains that
character, including quote, backslash and Unicode characters. This is not JSON
escaping: a written backslash followed by `u0041` yields `u0041`, not `A`.
The raw quoted spelling and original byte span remain available alongside the
decoded string. String expressions share this decoding but remain a distinct
`StringLiteral`; a path is never a string value. Path validity and filesystem
behavior belong to consumers.

`QualifiedName` retains its `namespace: Name`, ordered nonempty `members: Vec<Name>`
and full name span. Every segment retains its own byte span; no dotted/joined
string replaces that structure. Value references use `ExprKind::QualifiedName`;
ordinary value references remain `ExprKind::Name`. Calls use `NameRef::Local(Name)`
or `NameRef::Qualified(QualifiedName)` in `ExprKind::Call.function`, so a
positional constructor such as `orbit::Elements(1.0, q)` is a call whose head is
the qualified name. A type name is a `NameRef` too: `AnnotationKind::Named` and
`AnnotationKind::Apply.name`, as in `binary: orbit::Binary` or
`orbit::Pair<Real>`, the annotation span equal to the qualified name's for a bare
name. Declaration and pattern names stay local; qualified function definitions
remain outside this subset.

An explicit alias combined with any selector produces
`FormDiagnosticKind::UseAliasAndImports`, with the complete use-declaration span.
The CST grammar permits the combination; this AST source-form check rejects it.
`with`/hole clauses remain typed unsupported constructs rather than being dropped.
Namespace declarations and functors are not added. File selectors retain the file
head and absence of explicit alias so compiler analysis can apply its adopted default
namespace binding; this AST does not synthesize bindings, resolve names or decide
exports, collisions, cycles or builtin availability.

Changes to the `Use` fields or call head type need a deliberate update in
the compiler's source analysis and lockfile. Accepting a form in syntax does not promise
execution support.

## Strings, templates and structs

String and template normalization is the source interface under the
workspace's
[settled string semantics](../../cartan/docs/records/collections.md#structs-tuples-lists-and-strings).
`ExprKind::String(StringLiteral { form, raw, value })` covers `"…"` and, in
expression position, `"""…"""`; `form` is `StringForm::Quoted` or `Triple`, `raw`
is the written spelling including delimiters, and the expression span covers it.
Quoted text uses the path decoding rule above. Triple-quoted text is raw, except
that one LF or CRLF immediately after the opening delimiter is dropped and the
longest common run of leading spaces/tabs of the non-blank lines is removed; a
blank line shorter than that indentation becomes empty. A triple string standing
alone as an item is documentation, not an expression; see below.

A documentation string is text for people with no meaning to analysis.
`Prose { text, span }` keeps it, the span covering both delimiters. `text` is
what was written between the delimiters, without escape decoding, less three
removals: the opening delimiter's line when only spaces/tabs follow the
delimiter on it, the closing delimiter's line when only spaces/tabs precede the
delimiter on it (each with its line break), and then the triple-quoted text's
common indentation as above, a lone line's leading spaces/tabs included. Inner
line breaks, CRLF included, stay as written. Placement is positional, and blank
lines and comments between a documentation string and the item after it do not
matter:

- The document's first item, when it is a documentation string, is
  `Document.prose`, whatever follows it.
- Any other documentation string is `Item.prose` of the item after it, which
  must be a binding (`param` and pattern bindings included), `state`,
  function, fiber, sum, struct or braced Sum item. The item's own span excludes its
  documentation.
- Before a `use` line, a `step` block or another documentation string, or at the end of the document, it is refused with
  `FormDiagnosticKind::MisplacedDocumentation { next_span }`, spanning the
  documentation string; `next_span` covers the following item and is absent at
  the end. Before an item that fails to normalize, that item's error stands
  alone.

`ExprKind::Template(Template { form, pieces })` covers the tagged `f"…"` and
`f"""…"""` forms. Pieces stand in source order as `Piece::Text(TextPiece { raw,
value, span })` or `Piece::Hole(Hole { expr, format, span })`. Adjacent chunks and
escapes form one maximal text piece whose span and raw spelling cover what was
written; a piece whose decoded value is empty is omitted, so `f""` has no pieces
and adjacent holes have no text between them. `{{` and `}}` decode to braces in
both forms. Backslash escapes decode as quoted text in `f"…"`. In `f"""…"""`
a backslash is ordinary text, including before a hole or the closing delimiter,
and one or two quotation marks are text wherever three do not close the literal,
including directly before a hole or doubled brace. The raw form's newline and indentation removal applies
across its text pieces: lines continue through holes, and a hole counts as
non-blank content, so a line opening with a hole contributes no indentation.
Untagged literals keep braces as text.

A hole's span includes its braces and its `expr` is an ordinary expression,
resolved by consumers in the enclosing scope. `FormatSpec { precision, notation,
raw, span }` records the written format after the colon: `precision` is
`Precision { digits: u32, span }` for `.N`, and `notation` is `Notation::Sci` or
`Eng`. Its span includes the colon; `raw` excludes it. A point without a digit
count that fits `u32` yields `FormDiagnosticKind::FormatPrecision { written }`
spanning the point and digits. Remaining text other than `sci`/`eng` yields
`FormatNotation { written }` spanning that text. The precision range, which
values a format applies to, desugaring into joins, conversion and formatting
belong to the compiler and application. Syntax provides no runtime template parser.

`ItemKind::Struct(Struct { name, entries })` covers `kind P = {x: Real, …}`.
Each `StructEntry` retains `name`, `annotation` and the entry span in source
order, including duplicate keys; the compiler checks their semantic validity.
Annotations naming a struct use `AnnotationKind::Named`, and a brace
value remains `ExprKind::Map`. A struct declaration is a structural alias, not a
nominal constructor or type identity; the compiler interprets an annotated brace value
structurally through the alias, never from AST spelling alone.

`ItemKind::Protocol(Protocol { name, annotation })` covers
`protocol K = (T1, …, Tn) -> R` and `protocol P = {k: T -> R, …}`: a name for
what a parameter requires of a function, or of a struct that holds functions.
It is an alias, as a named fiber is: the annotation may be written wherever
the name stands, and an annotation naming one is `AnnotationKind::Named`. What
it names is an ordinary `Annotation`, so a name for a kind,
`protocol Scalar = Real`, is one too. A signature that stands as an annotation
of its own, as what a protocol names or as an entry of a struct type, is
`AnnotationKind::Signature(Box<Signature>)`, with the same `Signature` a
parameter's own annotation carries. A struct type with such an entry is a
protocol wherever it is written; a `kind` declaration names data and refuses
one as `SignatureOutsideParameter` at `SignaturePosition::KindDeclaration`.
Whether a protocol is admitted where it stands, and what satisfies it, belongs
to the compiler.

An inline struct type `{a: Real, b: Int}` written where an annotation stands is
`AnnotationKind::Struct(Vec<StructEntry>)`, using the same entries as a
declaration: source order, duplicate keys and an empty `{}` are preserved, and
entry types nest. The annotation span covers the braces. It is admitted wherever
a value annotation stands, including signature slots and results, struct entries,
fiber components and generic type arguments. The compiler decides the semantic
identity and eligibility of an inline Struct annotation; the parser records
its written fields.
`kind` declares either braced form, and the separator says which: `kind
Outcome = {ok: Int | retry}` is `ItemKind::SumKind(Sum { name, variants })`, a
braced Sum, and an inline `{ok: Int | retry}` is `AnnotationKind::SumKind(Vec<Variant>)`
with its span covering the braces. The `Variant`s are a sum fiber's: declared
order, duplicate names and `payload: None` for a unit variant. Braces keep a
braced Sum apart from a [sum fiber](#sum-fibers) even when every payload is a
fiber; a payload may be any annotation, an Array or a braced kind among them,
but not a signature, which is `SignatureOutsideParameter` at
`SignaturePosition::SumPayload`. `struct` is an ordinary name.

A brace roster is one run of members, `name` or `name: T`, and separators; a
member's own type takes no alternative, except before a one-argument
signature's arrow, as in `f: Int|None -> Int`. Source normalization reads it in
order. A bare `None` after a bar and an annotated member is that member's
absence alternative, `T|None` as an annotation writes it, never a variant, so
`{y: Real | None}` is a struct whose entry may be absent and
`{ok: Int | None | retry}` a braced Sum whose `ok` payload may be. Any other
bare `None` is `FormDiagnosticKind::AbsenceVariant` spanning it, and so is a
braced Sum's variant named `None` with a payload; a struct's entry may be named
`None`. Then a roster
separated only by `|` is a braced Sum, and one separated by `,` or newlines, or
holding a single member, is a struct. Writing both is `MixedSeparators`,
spanning the first separator of the second kind. A struct's entry written bare
is `UntypedEntry`, spanning the entry. A signature's result keeps its own
alternative: `{f: (Real) -> Real | None}` is one entry.

An inline product `(a: Real, b: Real)` written where a fiber type stands is
`AnnotationKind::Product(Vec<Component>)`, the components a `fiber`
declaration's body has, in source order with duplicates preserved; components
nest, and the annotation span covers the parentheses.

## Tuples and ordered value walks

Fixed positional annotations `[Int, Real]` use
`AnnotationKind::Tuple(Vec<Annotation>)`, preserving each written slot in order.
`[T; width]` uses `TupleRepeat { item, width }`; `TupleWidth::Number` retains a
`NumberLiteral` and `TupleWidth::Name` retains a `Name`, including `_`. The outer
annotation span includes the brackets; item and width spans identify the written
tokens. Normalization never expands the repeated form or converts its width to a
machine integer. Leading body locals accept repeated tuple annotations, including
nested and optional forms. The interpreter recognizes the annotated-local prefix
through `:=` before trying the competing map-value reading. Tree-sitter uses its existing
GLR alternatives; actual generated-parser execution remains unverified.
The compiler resolves width names and checks numeric validity and
eligibility. The existing grammar requires at least one explicit slot and does
not admit an empty `[]` annotation. `List<T>` remains an ordinary generic `Apply`.

Bracket literals retain `ExprKind::List(Vec<Expr>)` for API compatibility. The
accepted language contract assigns them fixed positional tuple identity; this
AST spelling does not classify them as Lists. The compiler assigns their
semantic type. See the workspace
[pattern contract](../../cartan/docs/records/patterns.md).

`each x in xs { value }` uses `ExprKind::Each(Box<Comprehension>)`, distinct from
`For` and reusing the ordered binder, collection and body expressions. Bare value
bodies and nested walks retain their original spans. Braced bodies keep their
ordinary local/result ordering and require exactly one result. Syntax preserves
collection expressions without deciding their eligibility, element type or
runtime length; the compiler owns those checks under the
[collection contract](../../cartan/docs/records/collections.md). Map-producing entry
bodies remain outside this normalization slice. AST admission does not establish
portable List storage or execution on any backend.

## Function-signature parameters

`scale(gain: Real) = fn(x: Real) { gain * x }` has a named equation with an
`ExprKind::Function { parameters, body }` on its right. The reserved word
`fn` opens the expression. The outer span covers the keyword through the
closing brace. The body is an `ExprKind::Body` whose span includes both
braces, even when it contains only one result. Calls retain their local or
qualified name as the head, as in `apply(scale(gain), x)`.

Function-signature parameters preserve written signatures. The compiler owns
overload semantics under the [language scope](../../cartan/docs/records/language-scope.md);
the [static-dispatch proposal](../../cartan/docs/work/static-multiple-dispatch.md)
records unresolved extensions, not parser guarantees. `Parameter.annotation` is
`Option<ParameterAnnotation>`: `ParameterAnnotation::Value(Annotation)` for an
ordinary type, or `ParameterAnnotation::Signature(Signature { arguments, result,
arrow_span, span })` for `g: (T1, …, Tn) -> R`, including `() -> R` and
`(T) -> R`. One argument may also be written without parentheses, `g: T -> R`,
which yields the same `Signature` with one argument. Argument and result slots
are ordinary `Annotation`s, including named types, generic applications, inline
Structs, Tuples, Sums and `T|None`. `(x: Real) -> R` reads as an inline product
argument, which is unsupported; there are no named signature
formals. `span` covers what was written through the result,
`arrow_span` covers `->`, every slot keeps its own span, and the parameter span
covers the whole `g: (…) -> R`. Unannotated and value-annotated parameters are
unchanged.

A signature describes the function a parameter accepts. Syntax adds no
overload marker, no result annotation on definitions, and no checks of whether
a formal must be annotated; overload sets, matching, specificity, conformance
and binding belong to the compiler.

A signature written anywhere else yields
`FormDiagnosticKind::SignatureOutsideParameter { position, signature_span }` with
the diagnostic span on its arrow. `SignaturePosition` is `Binding` (including
`param` and `state`), `Local`, `TypeArgument`, `SignatureArgument` or
`SignatureResult`. The last two reject signatures nested in another signature's
argument or result slot; a chained `T -> R -> S` therefore yields
`SignatureResult`. Struct entries and fiber
components take a bare fiber type in the grammar, so an arrow there is a
structured grammar error. Namespace declarations and `use` hole clauses keep
their unsupported-construct rejections.

The grammar tries a signature before the fiber-type reading inside a type
annotation, because fiber descriptions also open with a parenthesis and accept
`()`. The generated Tree-sitter grammar has not been generated or executed with
this alternative.

## Component reads and updates

Component reads, updates and patterns follow the workspace
[component reads and updates](../../cartan/docs/records/components-and-updates.md) record.
`key of value` is `ExprKind::Projection { key, value }`, where `key` is a
`ComponentKey`: `Name`, `Position(NumberLiteral)` or `Pair { row, column, span }`.
A number keeps its written spelling; analysis checks that it is an in-range
integer and that the key kind suits the value. A parenthesized key with other
than two positions is `FormDiagnosticKind::ComponentKeyPositions { found }`.
The grammar fixes precedence: `of` binds tighter than arithmetic, comparison,
power and unary minus, looser than postfix calls and indexing, and nests from the
right.

A product value or partial product `(D: 9.0, 0: x, (0, 1): 1.0)` is
`ExprKind::Product(Vec<ProductEntry { key, value, span }>)`, keeping source order
and duplicate keys for analysis to diagnose. `base but overrides` is
`ExprKind::Update { base, overrides, operator_span }`, where `operator_span`
covers the `but` keyword and `overrides` is any value. `but` binds looser than
`of` and arithmetic, groups left, and a line beginning with `but` continues the
previous expression. Every update law (keys, fitting, recursion over nested
partial products, arrays of products, structs) belongs to analysis.

## Conditionals

`if c { a } else { b }` is `ExprKind::If { condition, consequence, alternative }`.
Each branch is a braced body, written as any body is, with `:=` locals
beside exactly one result; it takes no `<-` write, which
is an unsupported construct there. A branch whose body holds only its result
normalizes to that result expression, with the result's own span; any other
branch is `ExprKind::Body`, spanning its braces. `else if` chains without
further braces, `if a { x } else if b { y } else { z }`, the alternative being
the inner conditional. Without `else` the alternative is absent.

The condition is read in the header zone, as a loop header and a `match`
scrutinee are, so the brace after it always opens the consequence and is never
a payload on the condition. The braces make the conditional a complete primary
expression: `if c { a } else { b } + 1` adds one to the whole conditional, and
no `else` is ever left for an inner `if` to take. The consequence's brace stands
on the condition's line and the alternative's on the `else` line; a missing one
is the grammar diagnostic `Rule::IfBody`. `else` is a continuation word, so a
line opening with `else` after the consequence's closing brace continues the
conditional. `then` is an ordinary name.

## Optional values

Optional surface syntax follows the workspace [optional values](../../cartan/docs/records/optional-values.md)
record. `T|None` in an annotation or type argument is
`AnnotationKind::Optional { value, none_span }`, and composes with parameter
signatures as an ordinary annotation. It is the only union: any other
alternative yields `FormDiagnosticKind::UnionAlternative` spanning that
alternative. A struct entry, in an alias, an inline struct or a nested one,
takes `T|None` as `StructEntry.annotation`; the entry is always present and its
value may be absent. In braces the roster reads that alternative, as
[structs](#strings-templates-and-structs) states, so a braced Sum's payload takes
one the same way. Fiber components take a bare fiber type, so an alternative
there is a grammar error.

`none` is `ExprKind::None`. A [conditional](#conditionals) without `else` is
`ExprKind::If` with `alternative: None`. `a ?? b` is
`ExprKind::Default { value, fallback, operator_span }`: one token,
right-associative, looser than arithmetic and tighter than comparisons and the
Boolean words, and a line beginning with `??` continues the previous expression.
The postfix mark `x?` is `ExprKind::Lift { value, mark_span }` wherever it is
written. Presence proofs, the left operand's optionality, fallback types and
whether a mark has an operation to lift through are analysis checks.

## Sum fibers

Sum declarations follow the workspace [sum fibers](../../cartan/docs/records/sum-fibers.md) record. `fiber Name =
(A: T | B)` is `ItemKind::Sum(Sum { name, variants })`; a product declaration
remains `ItemKind::Fiber`. Each `Variant { name, payload, span }` keeps declared
order and duplicate names, and a unit variant has `payload: None`. An inline
roster wherever a fiber type stands, including struct entries, fiber components,
type arguments and before `|None`, is `AnnotationKind::Sum(Vec<Variant>)` with
its span covering the parentheses. The grammar refuses a one-variant roster
and, where a type stands, mixed `,`/`|` separators. A roster or a product
description may open on the line after its parenthesis and close on a line of
its own, so variants may be written one to a line behind leading bars.

A constructor whose parentheses hold a tight `Name: value` argument is
`ExprKind::Construct { head, variant, payload: Some(_) }`. `head` is
`ConstructorHead::Named(NameRef)` or, for an inline roster such as
`(A: Real | B)(A: 1.0)`, `ConstructorHead::Inline { variants, span }`. An
inline head applied to one bare name, `(A: Real | B)(B)`, is a unit
constructor with `payload: None`. Naming other than one variant yields
`ConstructorVariantCount { found }`, and an inline head applied to anything
else yields `ConstructorWithoutVariant`, both spanning the parenthesized
arguments. `Mode(Binary)`, a headless `(B: x)` and a bare `Binary` stay
`Call`, `Product` and `Name`: only name resolution and the stated annotation
tell them from function calls, products and values. Variant membership, roster
duplicates, payload fitting, alias identity and array construction are analysis
checks.

`match s { A(x) { x }, Unit { 0 }, else { 1 } }` is
`ExprKind::Match(Box<Match { scrutinee, arms, otherwise }>)`. Each
`MatchArm { variant, payload, body, span }` keeps source order and repeated
variants; a bare unit arm, `Unit { … }`, has `payload: None`. `A(x)` and `A(_)`
carry the written pattern. `B(X: x, Y: y)` carries the same
`PatternKind::Components` payload as `B((X: x, Y: y))`, spanning the components
without the arm's parentheses. The final `else { … }` arm is
`ElseArm { body, span }`, its span starting at the keyword. Every arm's body is
braced and normalizes as a conditional's branch does: its result alone, or
`ExprKind::Body` where it holds locals. A missing brace after
an arm's pattern or its `else` is the grammar diagnostic `Rule::ArmBody`. A
second `else` arm yields `DuplicateElseArm { first_span }`, and a variant arm
after it yields `ArmAfterElse { else_span }`, each spanning the offending arm.
Arms separate by commas or newlines, and since `else` is a continuation word an
`else` arm may also follow an arm's closing brace directly. Coverage,
duplicate arms, parentheses against the roster, the scrutinee's type, arm
result meets and selected-arm demand are analysis checks; an empty or else-only
`match` normalizes.

## Update blocks

`step { … }` is `ItemKind::Step(Step { body, body_span })`, `body_span`
covering the braces. The braces hold one of three forms, and `StepBody` says
which:

- `StepBody::Writes(writes)`: `<-` writes alone, in source order, including
  duplicate targets. This is the unconditional update, every write committing
  together, and `step {}` holds none.
- `StepBody::Match { locals, decision }`: `:=` locals in source order, then
  one step match, which closes the block.
- `StepBody::If { locals, branches, otherwise }`: `:=` locals in source order,
  then one step `if`, which closes the block.

In the last two, a write beside the decision, a second decision, or any item
after it is an unsupported construct, as a local among plain writes is.

A step body holds no expression, so a `match` or an `if` there is always the
step's own; a pure `match` or `if` stands in a local's or a write's value, as
anywhere else.
`StepMatch { scrutinee, arms, otherwise, span }` reads its scrutinee, arm
heads, payload patterns and `else` arm exactly as a `match` expression does,
with the same `DuplicateElseArm` and `ArmAfterElse` refusals and the same
`Rule::MatchArms` and `Rule::ArmBody` diagnostics. Each `StepArm { variant,
payload, actions, body_span, span }` and `StepElse { actions, body_span, span
}` holds, in place of a result, the braced actions the arm takes when
selected, in source order:

- `StepAction::Local(Local)`: a `:=` local, read as any local.
- `StepAction::Write(Write)`: a `<-` write.
- `StepAction::Command(Command { name, argument, span })`: `:name`;
  `:name parameter = value` with `CommandArgument::Assign { parameter, value,
  span }`; or `:name value` with `CommandArgument::Value(value)`. A name
  followed by `=` is a parameter, and anything else is the one value. The
  command's span runs from the `:` through its argument, and an assignment's
  from the parameter through the value.

```cartan
step {
    match advance(n, cfl) {
        ok(value) {
            n <- value
            stamp <- n
        }
        retry {
            :set cfl = 1
        }
    }
}
```

A step `if` holds one `StepIfArm { condition, actions, body_span, span }` for
each `if` and `else if`, in source order and never none, and its required
`else` as `StepElse`. Each branch's actions are a step arm's, and its condition
stands in the header zone, as a conditional expression's does. `else if`
chains without further braces, and `else` is a continuation word, so a line
opening with `else` continues the `if`. A branch's span runs from its `if`, or
from the `else` of an `else if`; the `else`'s from its word. A branch with no
brace after its condition or its `else` is the grammar diagnostic
`Rule::IfBody`, and a step `if` with no `else` after its last branch is
`Rule::StepElse`, standing where the `else` was wanted: no update falls
through.

```cartan
step {
    dt := cfl * 2
    if done(u) {
        :exit
    } else if stalled(u, dt) {
        :set cfl = 0.5
    } else {
        u <- advance(u, dt)
    }
}
```

A command opens its item, so a value in a step arm, a local's, a write's or a
command argument's, takes no configuration zone of its own: a `:` opening the
next line is the next command. A configured value there stands in
parentheses, `u <- (f(v) : fast)`.

Command names and parameters are ordinary identifiers: Syntax reserves no
command word and states no command's meaning. Which variant has an arm, which
arm commits and which recovers, an arm both writing and running a command,
which commands exist, their arguments' types, a condition's type and the
write targets are analysis checks; each is located by the spans above.

## Init and run blocks

`init { … }` is `ItemKind::Init(Init { items, body_span })`, a run's
construction, `body_span` covering the braces. Its items keep source order,
and Syntax imposes none:

- `InitItem::Param(Binding)`: a `param` declaration written as a top-level
  Param is, `kind` being `BindingKind::Parameter`.
- `InitItem::Local(Local)`: a `:=` local.
- `InitItem::Write(Write)`: a `<-` write.

A `state` declared inside the block is an unsupported construct. A block with no
brace after `init` is the grammar diagnostic `Rule::InitBody`. Several `init`
blocks are each an item; that a document holds one, what its calculations may
read, which Params and States it names and that it gives each State one
initial value are analysis checks.

`run { … }` is `ItemKind::Run(Run { commands, body_span })`: commands only, in
source order, read as a step arm's are, so `run { :zones size(cons) }` holds one
command given one value. A block with no brace after `run` is `Rule::RunBody`.
Which commands a `run` block may hold and what they mean, analysis and the
session state.

```cartan
init {
    param n  = 100
    param ic = IC(Steady)
    initial := initial_cons(n, ic)
    cons <- initial
}

run {
    :zones size(cons)
}
```

A typed choice such as an initial condition is an ordinary Sum value: `IC(Steady)`
is a named head applied to a bare name, `ExprKind::Call` until name resolution,
and `IC(Shock: 2.0)` is `ExprKind::Construct`. `IC::Steady` is a qualified name,
not a constructor. `init` and `run` are reserved words, as `step` is; a
namespace body holds neither block, as it holds no `step`.

Neither block may carry documentation: a documentation string before one is
`MisplacedDocumentation`, as before a `step`.

## Maps and configurables

The brace-literal source interface uses
`ExprKind::Map(Vec<MapEntry>)` for static `name: value` entries and computed
`expression => value` entries, including mixed literals such as
`{name: 1, k => value}`. The variant name is not a semantic type: under the
accepted [collection contract](../../cartan/docs/records/collections.md#map-entries),
all-static literals represent Structs and any computed entry makes the literal
a Map. `{}` retains an empty entry vector; `{value}` remains a body. Syntax
does not infer a type for either form.

Each `MapEntry` has `key: MapKey`, `value: Expr`, full entry `span` and
`separator_span`. `MapKey::Static(Name)` retains exactly the written identifier
and its span. `MapKey::Computed(Expr)` retains the complete expression and its
span, including any grouping. A String literal before `=>` stays computed;
normalization neither folds it into a static name nor synthesizes a String
expression for a static field. Checking the required String key type belongs
to semantic analysis. Consumers must classify a literal before applying
Struct-specific checks; syntax acceptance does not establish compiler Map support.

The outer expression span includes braces. Entries stay in written order with
duplicates retained and no evaluation or collision policy inferred. Key/value
spans and nested supported expressions are preserved. `separator_span` covers
only the written `:` or `=>`, excluding leading whitespace and newlines. Both
separators admit line continuation before and after them. The CST's `map_entry`
node labels `key`, `separator` and `value` for both forms.

String typing, Map evaluation, duplicate handling and iteration semantics belong to
consumers and are not implemented here.

Static Struct consumers match `MapKey::Static` explicitly and handle `Computed`
before applying static-field rules. Each consumer owns its dependency revision.
The [AST tests](../tests/ast.rs) cover mixed entries, unchanged static/empty forms,
expression keys, UTF-8/order/spans, malformed arrows and retained unsupported
forms; the [CST tests](../tests/syntax.rs) cover entry field identity. Actual
Tree-sitter parser generation/execution remains unverified.

`a <> b` uses `ExprKind::MapJoin { left, right, operator_span }`. It retains the
existing additive precedence and left associativity: `a <> b <> c` means
`(a <> b) <> c`, and `a <> b + c` means `(a <> b) + c`. Syntax does not validate
operand types or implement strict joins, key compatibility or right bias.

`scale(2.0)(x)` and `(if c { f } else { g })(x)` use
`ExprKind::Apply { function, arguments }`: an expression applied to arguments.
`function` is a call, another application, or the expression inside
parentheses, and the span covers the whole application. Applications chain to
the left, so `make(a)(b)(c)` applies the result of `make(a)(b)`. The argument
parenthesis is immediate, as a named call's is, so `(f) (x)` is two values. A
named call stays `ExprKind::Call`, a roster in head position stays a
constructor, `(A | B)(B)`, and an indexed value or a product value is not
applied. Whether the head gives a function, and what applying it means, belong
to the compiler. The CST node is `apply_expression` with the fields `head` and
`arguments`.

`a | b` uses `ExprKind::Merge { left, right, operator_span }`, the keyed overlay
the workspace [collections](../../cartan/docs/records/collections.md) record
defines. It is the loosest operator, below the range, `??` and `but`, and groups
left: `a | b | c` means `(a | b) | c`, `u | e but (x: 1.0)` means
`u | (e but (x: 1.0))`, `a ?? b | c` means `(a ?? b) | c` and `0..n | m..k`
merges two ranges. A line beginning with `|` continues the previous expression,
and `operator_span` covers the bar alone. Syntax does not validate operand kinds
or implement the overlay.

The bar has two readings where a type stands: it separates a sum roster's
variants and introduces an annotation's `|None` alternative. In braces it
separates a braced Sum's variants unless `None` follows it. A value's
parentheses hold a merge, as in `(a | b)` and `(x: a | b, y: c)`, unless
arguments follow the closing parenthesis, which makes them an inline constructor
head, `(A | B)(B)`. A roster with mixed separators in that position is therefore
read as a product value, and the arguments after it are what the grammar
refuses.

`:base :over {body}` uses `ExprKind::Configurable { settings, body }`.
The nonempty ordered `Vec<SettingsAtom>` retains each atom's `value: Expr` and
introducing colon `operator_span`, including the leading colon. The `Body`
retains its own braces and ordered locals plus exactly one result, as for an
ordinary body. Single-atom forms include `:{c: 1} {c}`, `:base {c}` and
`:(base <> over) {c}`. Each atom uses the existing configuration-atom grammar:
named map, bare/qualified name, named call, index or parenthesized expression.
Joins inside atoms require parentheses. Each repeated atom has its own colon;
there is no implicit synthetic join node or synthetic operator span.

`value:settings` and `value.{key: expression}` use
`ExprKind::Configure { kind, target, settings, operator_span }`, where `kind` is
`ConfigureKind::Colon` or `ConfigureKind::Dot`. Both chain left at postfix
precedence, above arithmetic. Calls and indices within a colon atom bind to that
atom: `value:make(x):choices[i]` has two assignment links. A following literal-dot
link applies to the configured target. Dot accepts only a literal map in this
slice. Named-dot, parenthesized-dot and trailing-dot forms remain unsupported;
no source spelling for named closing is inferred. The `operator_span` fields
cover only the written `:`, `.` or `<>`, excluding continuation whitespace.
Other expression spans retain the complete written form and grouping.

These forms preserve source only. The compiler owns setting/default scopes, type
inference and fitting, duplicate/unknown-key diagnostics, joins, live substitution,
interface closing, configurable consumption and the prohibition on configurable
values nested inside settings. Syntax preserves such nested expressions when
otherwise supported so the compiler can diagnose them. No execution support
follows from AST acceptance.

Constructor chains and literal closing preserve written configurable forms.
Their meaning belongs to the [compiler](../../cartan-compiler/docs/design.md)
under the [language scope](../../cartan/docs/records/language-scope.md). Syntax
acceptance does not establish evaluation or expansion support.

## Normalization and diagnostics

Bare `i, j` and bracketed `[i, j]` patterns normalize to the same list-pattern
variant with the same ordered name structure. Their whole-pattern and child
spans remain different, matching the source. A scalar binder `i` stays a name;
it must not normalize to the singleton pattern `[i]`. Site patterns such as
`(rho, _, pre): Primitive` remain distinct from list patterns.

Under the workspace [patterns](../../cartan/docs/records/patterns.md) record,
`Head(p, …)` is `PatternKind::Constructor { head, items }`, `(k: p, …)` is
`PatternKind::Components(Vec<ComponentPattern { key, pattern, span }>)` with a
name or position `ComponentKey`, and `{ k, k2: p }` is
`PatternKind::Entries(Vec<EntryPattern { key, pattern, span }>)`, where a bare
key has no sub-pattern and binds its own name. All forms nest and stand wherever
a pattern is admitted. A constructor headed by an inline product description is
an `UnsupportedConstruct` of kind `described_head`. Constructor patterns are
not admitted at top level, so `P(a, b) = m` there is a function equation. Only a name, a discard `_` or a
positional tuple may carry a stated type; a typed discard takes part in overload
selection. Any other pattern with one yields
`FormDiagnosticKind::PatternTypeAnnotation { pattern_span }` spanning the type.
Arity, heads, keys, duplicates and names bound twice are analysis checks.

Grouping parentheses normalize away after form validation, with the outer
expression span covering the grouping. A comparison refuses an immediately
nested ungrouped comparison on its left; a range, open or not, refuses an
ungrouped range on either side. Checks read the CST before removing grouping. Thus `a < b == c`
and `a..b..c` fail, while `(a < b) == c` and `a..(b..c)` remain syntax trees
whose semantic validity is the consumer's responsibility.

Structured errors distinguish `Grammar(Diagnostic)` from
`Form(FormDiagnostic)`. Form diagnostics carry a span and typed kind with
relevant payloads: unsupported construct and its CST kind, comparison/range
chain, body result count, a use alias combined with selectors, malformed
format precision or notation, misplaced signatures, component keys of the
wrong length, stated types on patterns other than
names, discards and positional tuples, a type alternative other than `None`,
a brace roster's mixed separators, untyped struct entry or stray `None`,
and misplaced documentation. `Error::span()` returns the full byte range; errors
derive `Clone`, `Debug`, `PartialEq` and `Eq`. Grammar diagnostics are preserved
without rewriting. Normalization reports the first form error in each document
item, beside the grammar diagnostics of the items that failed to parse; it
returns no partial AST if any error occurs. Unsupported syntax is
rejected explicitly; declarations, options and clauses must never be silently
dropped. This scoped AST does not imply complete
language validation, and CST acceptance alone remains weaker evidence.

The grammar defines precedence and newline grouping; consumers preserve the
normalized tree's written association. Unary `+`
is `UnaryOperator::Plus` and stands wherever unary `-` does, so `+0.5` and
`-0.5` read alike. A line opening with `+` or `-` followed by whitespace
continues the line above as the binary operator, so a sum or difference may be
written one term to a line; a sign written against its operand begins a fresh
item, so `[1\n -2\n 3]` keeps three items and `[1\n + 2]` is the one item
`1 + 2`.

The value body preserves local/result order, including a local after the result.
The adapter must explicitly reject orders it cannot represent, rather than
misclassify them as invalid source syntax. Update bodies currently support
ordered writes only; other update-body forms are outside this AST subset.

Only the value annotations described above, the imports above,
and the listed expression forms are normalized. General `fold`,
guard/configuration clauses on reductions and inline-description pattern heads
return unsupported errors. Broader syntax restrictions such as periodic operands
or annotation-placement rules are not comprehensively validated. Names, type
existence, arity, domain/rank restrictions and numeric representability remain
analysis concerns.

A named entry may contain an ordinary value body, including one whose result
is a name. Speculative parsing preserves the structured diagnostics of an
actual typed local rather than applying type grammar to an entry's value.

## Literals for command lines

`literal::parse_literal(text, width)` reads text as exactly one literal,
spelled as in source, so every component's `--set NAME=VALUE` gives params
values the same way. It returns `Literal::Int(i32)`, `Real(Real)`, `Bool`,
`String` (the decoded text of a quoted or triple-quoted string) or `None`. A
number containing `.`, `e` or `E` is a Real, any other an Int; `_` digit
separators are allowed, and a leading `-` or `+` applies to a number. A Real is
converted once, directly from its decimal spelling, to the `RealWidth` the
caller passes, `F32` or `F64`, and comes back tagged as `Real::F32(f32)` or
`Real::F64(f64)`, so no binary64 value is recovered from a binary32 one and no
binary32 value is rounded by way of binary64. The width names a conversion
only; which width a run uses is the caller's policy. Errors are typed: `Syntax`
with the ordinary parse errors (an incomplete value is flagged as in source),
`NotLiteral` for any other expression, including tagged templates, and
`IntRange` or `RealRange` for a number outside signed 32-bit Int or not finite
at the width asked for.

`literal::number(written, width)` is the one conversion of a number spelling,
such as the text of an `ExprKind::Number`, to `Literal::Int` or `Literal::Real`
by the same rules, and `literal::signed_number(written, negative, width)` the
same under a written sign, failing with `NumberError::IntRange` or `RealRange`.
The compiler converts source numbers through them, so source and `--set` values
agree at each width.

`literal::parse_assignment(text, width)` splits `NAME=VALUE` at the first `=`. The name
must be a word that is not a reserved word. Errors are `MissingEquals`,
`InvalidName` and `Value`, whose literal-error spans index the whole assignment
text, so a consumer can show the value in place. Whether a value specializes code or
is passed at run time, and checking it against a param's declared type, belong
to the consumer.

## Selecting one item

`selection::Selector` is the one spelling of an inspection selector, shared by
Syntax and its consumers: `Binding(name)` or `Update(index)`. `Selector::parse`
reads `update` as `update:0`, `update:N` with decimal digits only, and any other
text without whitespace, `:` or `=` as a binding name; everything else is
`SelectorError::Malformed`. `update` is a selector spelling, not a language
keyword. `Display` writes `name` or `update:N`, and the default is `main`.

`selection::select(&Document, &Selector)` returns the one top-level item of the
root document that the selector names, reading written syntax only:

- A binding name matches a top-level binding whose pattern binds it (ordinary
  or `param`, including a name inside a pattern), a `state` of that name or a
  function equation of that name. Imports, type declarations and update,
  `init` and `run` blocks bind no selectable name. Several matches are
  `SelectionError::AmbiguousBinding` with each candidate's span; none is
  `UnknownBinding` with the names that are written, in source order.
- `update:N` selects the entire Nth top-level `step` block in source order,
  numbered from zero. A missing index is `UnknownUpdate` with the block count.
  `selection::updates` lists the blocks.

Selection reads written items in the root document. The compiler determines
whether a selected item is a meaningful program value.

## Adopted source contracts

These form rules are adopted design. List patterns stay distinct from site
patterns, written grouping is checked before parentheses are removed, and a body
requires exactly one result without requiring it to come last. The normalizer is
implemented over this component's CST; adopting these rules adds no evaluation,
semantic analysis or full-language obligations.

For imports, an alias combined with selectors is refused and quoted paths decode
with the exact backslash rule above, so syntax and module loading cannot diverge.
The import prerequisite adds no module execution, functors or builtin catalogue.

For strings and templates, the decoding, dedent, brace and format-spec rules
above are the adopted behavior. Every piece keeps spans and raw spelling,
malformed forms are typed errors rather than rendered refusals, text pieces are
never empty, and raw-form dedent follows lines across holes directly rather than
joining text around a separator character, so any character, U+0001 included,
may appear in text.

## Local dependency delivery

Workspace consumers follow the shared
[dependency policy](../../cartan/docs/records/local-git-dependencies.md). Each consumer
owns its dependency declaration and lockfile, which records the consumed commit.
The supplier includes the local `support/treegram` package. Working-tree edits
and branch switches do not change a consumer's locked revision; consumers adopt
a tested supplier commit deliberately. Dependency caches are not editing locations.

Syntax owns interface changes and their verification. The compiler and
application own their adapters and downstream checks. Public distribution must
not depend on a particular machine's checkout locations; this library builds
from its repository without adjacent checkouts.

## Verification and ownership

The [AST tests](../tests/ast.rs) check representative structure, spans, body
order, pattern normalization, grouping, precedence, annotations, unsupported
clauses and complete grammar-error preservation.
Existing [CST tests](../tests/syntax.rs) retain the grammar/editor checks.
The compiler verifies its adapter and source-to-graph behavior independently.

The syntax component owns implementation here; the compiler owns the adapter and
consumer dependency declaration and lockfile in its repository.
