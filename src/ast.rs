//! Source AST for the numerical workload subset, without semantic analysis.
//!
//! All spans are half-open UTF-8 byte offsets into the original input. Unsupported
//! grammar constructs return structured errors instead of being omitted.

mod normalize;
mod text;

use crate::{Diagnostic, Span};

/// A complete source document, preserving declaration order and source text.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Document {
    #[cfg_attr(feature = "serde", serde(skip))]
    pub source: String,
    /// The documentation string written as the document's first item.
    pub prose: Option<Prose>,
    pub items: Vec<Item>,
}

/// A documentation string: text for people, with no meaning to analysis.
/// `text` is what was written between the delimiters, without escape
/// decoding, less the opening delimiter's line when nothing but spaces/tabs
/// follow the delimiter on it, the closing delimiter's line when nothing but
/// spaces/tabs precede the delimiter on it (each with its line break), and the
/// longest common run of leading spaces/tabs of the non-blank lines; a blank
/// line shorter than that run becomes empty. `span` covers the delimiters.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Prose {
    pub text: String,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Name {
    pub text: String,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Item {
    pub kind: ItemKind,
    /// The documentation string written directly before a binding, function,
    /// fiber, sum, struct, module or braced Sum item; always absent on any other item.
    /// The item's span excludes it.
    pub prose: Option<Prose>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum ItemKind {
    Use(Vec<Use>),
    Module(Module),
    Binding(Binding),
    State(StateDeclaration),
    Fiber(Fiber),
    Sum(Sum),
    Struct(Struct),
    SumKind(Sum),
    Protocol(Protocol),
    Function(Function),
    Step(Step),
    Screen(Screen),
    Terminal(Terminal),
    Run(Run),
}

impl Item {
    /// Names introduced by this declaration, in written order. Selections
    /// can introduce names only after resolution.
    pub fn names(&self) -> Vec<&Name> {
        use ItemKind::*;
        vec![match &self.kind {
            Module(module) => &module.name,
            Binding(binding) => return binding.pattern.names(),
            State(state) => &state.name,
            Function(function) => &function.name,
            Fiber(fiber) => &fiber.name,
            Sum(sum) | SumKind(sum) => &sum.name,
            Struct(shape) => &shape.name,
            Protocol(protocol) => &protocol.name,
            Use(_) | Step(_) | Screen(_) | Terminal(_) | Run(_) => return Vec::new(),
        }]
    }
}

impl Pattern {
    /// The names bound by a pattern, including shorthand Struct entries.
    pub fn names(&self) -> Vec<&Name> {
        let mut names = Vec::new();
        self.collect_names(&mut names);
        names
    }

    fn collect_names<'a>(&'a self, names: &mut Vec<&'a Name>) {
        match &self.kind {
            PatternKind::Name(name) => names.push(name),
            PatternKind::List(patterns)
            | PatternKind::Site(patterns)
            | PatternKind::Constructor {
                items: patterns, ..
            } => {
                for pattern in patterns {
                    pattern.collect_names(names);
                }
            }
            PatternKind::Components(components) => {
                for component in components {
                    component.pattern.collect_names(names);
                }
            }
            PatternKind::Entries(entries) => {
                for entry in entries {
                    match &entry.pattern {
                        Some(pattern) => pattern.collect_names(names),
                        None => names.push(&entry.key),
                    }
                }
            }
            PatternKind::Wildcard => {}
        }
    }
}

/// A lexical scope of declarations, sharing the document's source offsets.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Module {
    pub name: Name,
    pub items: Vec<Item>,
}

/// One name or member path, optionally followed by a group or star.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Use {
    pub head: Name,
    pub members: Vec<Name>,
    pub selection: Option<ImportSelection>,
}

/// A selector's span includes `::` and its star or braced list.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ImportSelection {
    pub kind: Imports,
    pub span: Span,
}

/// An explicit namespace followed by one or more member names.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct QualifiedName {
    pub namespace: Name,
    pub members: Vec<Name>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum NameRef {
    Local(Name),
    Qualified(QualifiedName),
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum Imports {
    All { span: Span },
    Names(Vec<Name>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum BindingKind {
    Ordinary,
    Parameter,
    /// A root literal that an input handler may update.
    Data,
}

/// A binding, including `param n = e` and `data done = false`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Binding {
    pub kind: BindingKind,
    pub pattern: Pattern,
    pub annotation: Option<Annotation>,
    pub value: Expr,
}

/// `state name: T = e`: a State, its optional stated type and its
/// initializer, which may be a braced body. What an initializer may read,
/// analysis states.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct StateDeclaration {
    pub name: Name,
    pub annotation: Option<Annotation>,
    pub initializer: Expr,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Fiber {
    pub name: Name,
    pub components: Vec<Component>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Component {
    pub name: Name,
    pub annotation: Annotation,
    pub span: Span,
}

/// A sum roster under an alias name: `fiber Shape = (A: Real | B)` declares
/// a sum fiber, [`ItemKind::Sum`], and `kind Outcome = {ok: Int | retry}` a
/// braced Sum, [`ItemKind::SumKind`], whose payloads may be any kind.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Sum {
    pub name: Name,
    pub variants: Vec<Variant>,
}

/// One variant of a sum roster, in declared order. Duplicate names are kept;
/// graph owns roster checks. A unit variant has no payload.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Variant {
    pub name: Name,
    pub payload: Option<Annotation>,
    pub span: Span,
}

/// A named struct shape, `kind P = {x: Real, y: Real}`. Entries keep source
/// order and duplicate keys; graph owns duplicate, empty-struct and kind
/// diagnostics.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Struct {
    pub name: Name,
    pub entries: Vec<StructEntry>,
}

/// `protocol Physics = { pressure: Cons -> Real }` or
/// `protocol Riemann = (Cons, Cons) -> Cons`: a name for what a parameter
/// requires. It is an alias: the annotation may be written wherever the
/// name stands.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Protocol {
    pub name: Name,
    pub annotation: Annotation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct StructEntry {
    pub name: Name,
    pub annotation: Annotation,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Function {
    pub name: Name,
    pub parameters: Vec<Parameter>,
    pub body: Expr,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Parameter {
    pub pattern: Pattern,
    pub annotation: Option<ParameterAnnotation>,
    pub span: Span,
}

/// A parameter's written type: an ordinary value type, or the signature of a
/// function the parameter receives.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum ParameterAnnotation {
    Value(Annotation),
    Signature(Signature),
}

/// `(T1, …, Tn) -> R`, or `T -> R` for one argument; `span` covers what was
/// written, through the result.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Signature {
    pub arguments: Vec<Annotation>,
    pub result: Annotation,
    pub arrow_span: Span,
    pub span: Span,
}

/// The role of an annotation when deciding where a function signature may stand.
/// The same policy applies after a name is resolved to an annotation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignatureContext {
    Value,
    Parameter,
    ProtocolDefinition,
    StructTypeEntry,
}

impl SignatureContext {
    pub const fn allows_signature(self) -> bool {
        match self {
            Self::Value => false,
            Self::Parameter | Self::ProtocolDefinition | Self::StructTypeEntry => true,
        }
    }
}

/// Where a function signature was written outside a parameter annotation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum SignaturePosition {
    /// A document binding, including `param` and `state` declarations.
    Binding,
    /// A body local.
    Local,
    /// A generic type argument such as `List<(Real) -> Real>`.
    TypeArgument,
    /// An argument slot of another signature.
    SignatureArgument,
    /// The result slot of another signature.
    SignatureResult,
    /// An entry of a `kind` declaration's struct, which names data. A
    /// `protocol` declaration names a struct type whose entries are
    /// signatures.
    KindDeclaration,
    /// A payload of a braced Sum, declared or inline, which carries data.
    SumPayload,
    /// A payload-kind match arm head.
    MatchPayload,
}

/// An anonymous terminal can bind its dimensions inside the value body.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Terminal {
    pub size: Option<Pattern>,
    pub body: Body,
}

/// An anonymous screen binds its dimensions and optional clock inside
/// the braces. The result follows every declaration and update.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Screen {
    pub size: Pattern,
    pub time: Option<Name>,
    /// The name after `with`. Analysis says which one there is.
    pub session: Option<Name>,
    pub items: Vec<ScreenItem>,
    pub result: Expr,
    pub body_span: Span,
}

/// Items before the screen's final expression, in source order.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum ScreenItem {
    Window(Expr),
    State(StateDeclaration),
    Local(Local),
    Handle(Handler),
    Step(ScreenStep),
}

/// `handle e { … }` binds an event for the actions of its body.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Handler {
    pub event: Name,
    pub actions: Vec<StepAction>,
    pub span: Span,
}

/// A periodic screen update, optionally guarded by a `while` condition.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ScreenStep {
    pub period: Expr,
    pub guard: Option<Expr>,
    pub actions: Vec<StepAction>,
    pub span: Span,
}

/// A `step { ... }` block containing unconditional writes, or a final step
/// match or step `if`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Step {
    pub body: StepBody,
    pub body_span: Span,
}

/// What an update block holds.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum StepBody {
    /// `step { x = e, u <- x, … }`: locals and writes in source order, one
    /// unconditional update. The grammar admits no command here.
    Actions(Vec<StepAction>),
    /// `step { x = e … match s { … } }`: locals in source order, then the
    /// match whose selected arm decides the update.
    Match {
        locals: Vec<Local>,
        decision: Box<StepMatch>,
    },
    /// `step { x = e … if c { … } else if d { … } else { … } }`: locals in
    /// source order, then the conditional whose first branch with a true
    /// condition decides the update, or else its `else`. Branches keep
    /// source order, one for each `if` and `else if`; the `else` is
    /// required, so no update falls through.
    If {
        locals: Vec<Local>,
        branches: Vec<StepIfArm>,
        otherwise: StepElse,
    },
}

/// `if c { … }` or `else if c { … }` in a step `if`: the condition and the
/// actions the branch takes when it is chosen. `body_span` covers its
/// braces; `span` runs from the `if`, or from the `else` of an `else if`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct StepIfArm {
    pub condition: Expr,
    pub actions: Vec<StepAction>,
    pub body_span: Span,
    pub span: Span,
}

/// `match s { A(x) { … }, B { … }, else { … } }` closing an update block. Arms
/// keep source order and duplicates; graph owns roster coverage and arm
/// effects.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct StepMatch {
    pub scrutinee: Expr,
    pub arms: Vec<StepArm>,
    /// The final `else` arm, when written.
    pub otherwise: Option<StepElse>,
    pub span: Span,
}

/// One variant's arm of a step match: a match arm's head, and the actions the
/// arm takes when selected. `body_span` covers its braces.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct StepArm {
    pub head: MatchArmHead,
    pub actions: Vec<StepAction>,
    pub body_span: Span,
    pub span: Span,
}

/// `else { … }` in a step match or a step `if`; the span starts at the
/// keyword.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct StepElse {
    pub actions: Vec<StepAction>,
    pub body_span: Span,
    pub span: Span,
}

/// A chain of `if` and `else if` among the actions of a screen. Without an
/// `else`, an invocation may select no branch.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct StepIf {
    pub branches: Vec<StepIfArm>,
    pub otherwise: Option<StepElse>,
    pub span: Span,
}

/// One action of a step, a handler or an arm, in source order. A decision
/// stands only among the actions of a screen, where its arms may hold
/// others. A science step has its one decision in [`StepBody`]. An arm
/// holding both writes and commands keeps both, located, for analysis.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum StepAction {
    Local(Local),
    Write(Write),
    Command(Command),
    Match(Box<StepMatch>),
    If(Box<StepIf>),
}

/// A command in a step, a handler or a `run` block, with an optional
/// argument and condition, as in `:step 10 while t < 1`. The span runs
/// from the colon through the last token in `:exit` or `:zones size(u)`.
/// Analysis and the session determine its meaning.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Command {
    pub name: Name,
    pub argument: Option<Expr>,
    pub condition: Option<Expr>,
    pub span: Span,
}

/// `run { … }`: the session commands a run takes as its defaults, in source
/// order. `body_span` covers the braces.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Run {
    pub commands: Vec<Command>,
    pub body_span: Span,
}

/// `u <- e`: a write names a whole State.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Write {
    pub target: Name,
    pub value: Expr,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Annotation {
    pub kind: AnnotationKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum AnnotationKind {
    /// A type name, `Real` or `orbit::Binary`.
    Named(NameRef),
    /// A type name applied to arguments, `Vector<Real, 2>`.
    Apply {
        name: NameRef,
        arguments: Vec<TypeArgument>,
    },
    /// An inline struct type `{a: Real, b: Int}`, possibly empty; the
    /// annotation span covers the braces. An entry may be a signature, which
    /// makes the struct type a protocol for a struct that holds functions.
    Struct(Vec<StructEntry>),
    /// A function signature where it stands as an annotation of its own: an
    /// entry of a struct type, or what a `protocol` names. A parameter's own
    /// signature is `ParameterAnnotation::Signature`.
    Signature(Box<Signature>),
    /// Fixed positional annotations, `[Int, Real]`, in source order.
    Tuple(Vec<Annotation>),
    /// `[T; width]`, preserving the width without expanding the entries.
    TupleRepeat {
        item: Box<Annotation>,
        width: TupleWidth,
    },
    /// An inline product `(x: Real, y: Real)`, its components as a
    /// declaration's; the span covers the parentheses.
    Product(Vec<Component>),
    /// An inline sum roster `(A: Real | B)`; the span covers the parentheses.
    Sum(Vec<Variant>),
    /// An inline braced Sum `{ok: Int | retry}`, whose payloads may be any
    /// kind; the span covers the braces.
    SumKind(Vec<Variant>),
    /// `T|None`, the only union the type language admits.
    Optional {
        value: Box<Annotation>,
        /// The `None` alternative.
        none_span: Span,
    },
}

/// A tuple repetition width as written; analysis resolves names and validates
/// numeric widths. A name `_` remains distinct from every numeric width.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum TupleWidth {
    Number(NumberLiteral),
    Name(Name),
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum TypeArgument {
    Type(Annotation),
    Number { text: String, span: Span },
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Pattern {
    pub kind: PatternKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum PatternKind {
    Name(Name),
    Wildcard,
    /// Both `a, b` and `[a, b]` normalize to this variant.
    List(Vec<Pattern>),
    /// Positional product destructuring, distinct from a list pattern.
    Site(Vec<Pattern>),
    /// `Head(p, …)`: a named product's components in declared order.
    Constructor {
        head: Name,
        items: Vec<Pattern>,
    },
    /// `(k: p, …)`: components by name or position, in any order.
    Components(Vec<ComponentPattern>),
    /// `{ k, k2: p }`: struct fields or Map entries by key.
    Entries(Vec<EntryPattern>),
}

/// One `k: p` of a named-components pattern; `k` is a name or position.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ComponentPattern {
    pub key: ComponentKey,
    pub pattern: Pattern,
    pub span: Span,
}

/// One entry of a brace pattern. A bare key (`pattern: None`) binds the
/// key's own name; `k: p` reads key `k` into `p`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct EntryPattern {
    pub key: Name,
    pub pattern: Option<Pattern>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum ExprKind {
    Number(String),
    Bool(bool),
    String(StringLiteral),
    Template(Template),
    Name(Name),
    QualifiedName(QualifiedName),
    Unary {
        operator: UnaryOperator,
        operand: Box<Expr>,
    },
    Binary {
        operator: BinaryOperator,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// `if c { a } else { b }`; without `else` the alternative is absent. A
    /// branch whose body holds only its result is that result, and any other
    /// branch is an [`ExprKind::Body`]; an `else if` alternative is the inner
    /// conditional.
    If {
        condition: Box<Expr>,
        consequence: Box<Expr>,
        alternative: Option<Box<Expr>>,
    },
    /// The literal `none`.
    None,
    /// `value ?? fallback`, the presence default.
    Default {
        value: Box<Expr>,
        fallback: Box<Expr>,
        /// The `??` token alone.
        operator_span: Span,
    },
    /// `value?`, the absence-lifting mark.
    Lift {
        value: Box<Expr>,
        /// The `?` alone.
        mark_span: Span,
    },
    /// `fn(x: Real) { gain * x }`. The body is a braced [`ExprKind::Body`].
    Function {
        parameters: Vec<Parameter>,
        body: Box<Expr>,
    },
    Call {
        function: NameRef,
        arguments: Vec<Expr>,
    },
    /// `scale(2.0)(x)` and `(if c { f } else { g })(x)`: an expression applied
    /// to arguments. `function` is a call, another application or the
    /// expression inside parentheses. Whether it gives a function belongs to
    /// analysis.
    Apply {
        function: Box<Expr>,
        arguments: Vec<Expr>,
    },
    /// A constructor naming variants, `Shape(A: 1.0)` or `(A: Real | B)(B)`,
    /// with every argument kept in source order. Analysis decides by what
    /// the head names: a Sum's constructor names one variant. A named head
    /// applied to a bare name, `Mode(Binary)`, stays a [`ExprKind::Call`],
    /// since only name resolution can tell it from a function call.
    Construct {
        head: ConstructorHead,
        arguments: Vec<VariantArgument>,
    },
    Index {
        target: Box<Expr>,
        indices: Vec<Expr>,
    },
    /// `key of value`, reading one component.
    Projection {
        key: ComponentKey,
        value: Box<Expr>,
    },
    /// A product value or partial product `(D: 1.0, 0: x)`, entries in source
    /// order with duplicate keys kept for analysis to diagnose.
    Product(Vec<ProductEntry>),
    /// `base but overrides`: a new value with the named components replaced.
    Update {
        base: Box<Expr>,
        overrides: Box<Expr>,
        /// The `but` keyword alone.
        operator_span: Span,
    },
    List(Vec<Expr>),
    /// A brace literal, retaining static `name: value` and computed
    /// `expression => value` entries without classifying its semantic type.
    Map(Vec<MapEntry>),
    MapJoin {
        left: Box<Expr>,
        right: Box<Expr>,
        operator_span: Span,
    },
    /// `left | right`, the keyed overlay in which the right operand wins.
    Merge {
        left: Box<Expr>,
        right: Box<Expr>,
        /// The `|` alone.
        operator_span: Span,
    },
    Range {
        start: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
        inclusive: bool,
    },
    Periodic(Box<Expr>),
    Body(Body),
    For(Box<Comprehension>),
    /// A value-producing ordered walk, `each x in xs { value }`.
    /// Collection eligibility and result element types belong to analysis.
    Each(Box<Comprehension>),
    Reduce(Box<Reduction>),
    Match(Box<Match>),
}

/// The written head of a sum constructor.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum ConstructorHead {
    /// An alias name, possibly qualified.
    Named(NameRef),
    /// An inline roster; the span covers its parentheses.
    Inline { variants: Vec<Variant>, span: Span },
}

/// One argument of a constructor: the variant it names and the payload it
/// holds. A unit variant has no payload.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct VariantArgument {
    pub variant: Name,
    pub payload: Option<Expr>,
}

/// The literal key of a component read or product entry.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum ComponentKey {
    /// A named component.
    Name(Name),
    /// A position, by its written spelling; analysis checks that it is an
    /// in-range integer.
    Position(NumberLiteral),
    /// `(row, column)` for a two-index fiber; the span covers the parentheses.
    Pair {
        row: NumberLiteral,
        column: NumberLiteral,
        span: Span,
    },
}

/// A numeric literal kept as written.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NumberLiteral {
    pub text: String,
    pub span: Span,
}

/// One `key: value` entry of a product value or partial product.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ProductEntry {
    pub key: ComponentKey,
    pub value: Expr,
    pub span: Span,
}

/// A brace-literal entry, preserving source order and duplicate keys.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct MapEntry {
    pub key: MapKey,
    pub value: Expr,
    pub span: Span,
    /// The `:` or `=>` alone, excluding leading newlines and whitespace.
    pub separator_span: Span,
}

/// A static field name or a computed key expression. Syntax does not check
/// that a computed key produces a String or fold it into a static name.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum MapKey {
    Static(Name),
    Computed(Expr),
}

/// Whether a string or template was written with one or three quotation marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum StringForm {
    Quoted,
    Triple,
}

/// A string expression. `raw` is the written spelling including delimiters and
/// `value` the decoded text.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct StringLiteral {
    pub form: StringForm,
    pub raw: String,
    pub value: String,
}

/// A tagged `f"…"` or `f"""…"""` literal, without desugaring or formatting.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Template {
    pub form: StringForm,
    /// Source order. Adjacent text is one piece and no text piece is empty.
    pub pieces: Vec<Piece>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum Piece {
    Text(TextPiece),
    Hole(Hole),
}

/// Text between holes; `span` and `raw` cover its written chunks and escapes.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct TextPiece {
    pub raw: String,
    pub value: String,
    pub span: Span,
}

/// One `{expr}` or `{expr:format}` hole; `span` includes both braces.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Hole {
    pub expr: Expr,
    pub format: Option<FormatSpec>,
    pub span: Span,
}

/// A hole's written format: digits after the point and notation. Consumers
/// validate the precision range and which values a format applies to.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct FormatSpec {
    pub precision: Option<Precision>,
    pub notation: Option<Notation>,
    /// The spelling after the colon.
    pub raw: String,
    /// Includes the colon.
    pub span: Span,
}

/// `.3`; the span covers the point and its digits.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Precision {
    pub digits: u32,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum Notation {
    Sci,
    Eng,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum UnaryOperator {
    Negate,
    Plus,
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum BinaryOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
    FloorDivide,
    Power,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    And,
    Or,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Body {
    /// One result stands anywhere among the locals.
    pub items: Vec<BodyItem>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum BodyItem {
    Local(Box<Local>),
    Result(Expr),
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Local {
    pub pattern: Pattern,
    pub annotation: Option<Annotation>,
    pub value: Expr,
    pub span: Span,
}

impl Local {
    /// The name `f` where this local is written as the definition
    /// `f(x) = e`. Its value is then the function, which spans the whole
    /// local, as no value after an `=` does.
    pub fn defines(&self) -> Option<&Name> {
        match (&self.pattern.kind, &self.value.kind) {
            (PatternKind::Name(name), ExprKind::Function { .. })
                if self.value.span == self.span =>
            {
                Some(name)
            }
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Comprehension {
    pub binder: Pattern,
    pub collection: Expr,
    pub body: Expr,
}

/// `match s { A(x) { e }, Unit { e }, else { e } }`. Arms keep source order and
/// duplicates; graph owns roster coverage and arm agreement.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Match {
    pub scrutinee: Expr,
    pub arms: Vec<MatchArm>,
    /// The final `else` arm, when written.
    pub otherwise: Option<ElseArm>,
}

/// One variant's arm. A bare unit arm has no payload pattern; `B(X: x, Y: y)`
/// has the same `PatternKind::Components` payload as `B((X: x, Y: y))`. The
/// braced body normalizes as a conditional's branch does: its result alone,
/// or an [`ExprKind::Body`] where it holds locals.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct MatchArm {
    pub head: MatchArmHead,
    pub body: Expr,
    pub span: Span,
}

/// The variant selection and payload binding shared by expression and step arms.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum MatchArmHead {
    Named {
        variant: Name,
        payload: Option<Pattern>,
    },
    /// `(x: K)` or `(_: K)`, with a name or wildcard as the whole-payload binding.
    PayloadKind {
        binding: Pattern,
        annotation: Annotation,
    },
}

/// `else { e }`; the span starts at the keyword, and the body normalizes as
/// a variant arm's does.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ElseArm {
    pub body: Expr,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Reduction {
    pub accumulator: Name,
    pub seed: Expr,
    pub binder: Pattern,
    pub collection: Expr,
    pub body: Body,
}

/// Syntax failures retain their complete grammar or normalization facts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Grammar(Diagnostic),
    Form(FormDiagnostic),
}

impl Error {
    pub fn span(&self) -> Span {
        match self {
            Self::Grammar(diagnostic) => diagnostic.span,
            Self::Form(diagnostic) => diagnostic.span,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormDiagnostic {
    pub kind: FormDiagnosticKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormDiagnosticKind {
    /// A valid grammar construct outside this AST's supported subset: its
    /// node kind, and the label of the field it stands in, if any, which
    /// names its part of the construct whatever its value is, as `guard`
    /// names a reduction's `while` clause.
    UnsupportedConstruct {
        kind: String,
        field: Option<String>,
    },
    ComparisonChain,
    RangeChain,
    /// `periodic` written on the periodic axis `..a..b`, which already wraps.
    PeriodicTwice,
    BodyResultCount {
        found: usize,
    },
    /// A format's point is not followed by a digit count that fits `u32`.
    FormatPrecision {
        written: String,
    },
    /// A format's text after any precision is neither `sci` nor `eng`.
    FormatNotation {
        written: String,
    },
    /// A function signature written where only a value type is admitted. The
    /// diagnostic span is the offending arrow.
    SignatureOutsideParameter {
        position: SignaturePosition,
        signature_span: Span,
    },
    /// A parenthesized component key with other than two positions.
    ComponentKeyPositions {
        found: usize,
    },
    /// A type alternative other than `None`, as in `Real|Int`; the span is the
    /// alternative.
    UnionAlternative,
    /// A braced kind separating its members with both `|` and `,` or a
    /// newline, once each `| None` is read as an absence alternative; the span
    /// is the first separator of the kind the roster's first separator is not.
    MixedSeparators,
    /// A struct entry written as a bare name, with no `:` and kind; the span
    /// is the entry.
    UntypedEntry,
    /// `None` written as a member of a braced kind rather than as the absence
    /// alternative of the annotated member before it, as in `{a | None}` or
    /// `{a: Real | None | None}`, or named as a braced Sum's variant with a
    /// payload, as in `{None: Int | retry}`; the span is the `None`. A struct
    /// entry may be named `None`.
    AbsenceVariant,
    /// A stated type on a pattern other than a name, discard or positional tuple. The
    /// diagnostic span is the type; `pattern_span` covers the pattern.
    PatternTypeAnnotation {
        pattern_span: Span,
    },
    /// An inline sum head applied to something other than one bare unit-variant
    /// name, as in `(A: Real | B)(1.0)`; a bare payload never chooses a
    /// variant. The span covers the parenthesized arguments.
    ConstructorWithoutVariant,
    /// The `if` of a science step has no final `else`, so an update could
    /// select no branch. The span is the `if`.
    StepElse,
    /// A second `else` arm in one `match`; the span is the second arm and
    /// `first_span` the first.
    DuplicateElseArm {
        first_span: Span,
    },
    /// A variant arm written after the `else` arm; the span is that arm and
    /// `else_span` the `else` arm.
    ArmAfterElse {
        else_span: Span,
    },
    /// A documentation string standing before something other than a binding,
    /// function, fiber, sum, struct or braced Sum item, other than as the
    /// document's first item. The diagnostic span is the documentation string;
    /// `next_span` is the item after it, absent at the end of the document.
    MisplacedDocumentation {
        next_span: Option<Span>,
    },
}

/// Parse and normalize the supported source subset. No partial AST is returned.
pub fn parse_document(source: &str) -> Result<Document, Vec<Error>> {
    let tree = crate::parse_document(source);
    let (prose, items) = normalize::document(&tree)?;
    Ok(Document {
        source: tree.source,
        prose,
        items,
    })
}

pub(crate) fn check_document(tree: &crate::SyntaxTree) -> Result<(), Vec<Error>> {
    normalize::document(tree).map(drop)
}

/// Parse and normalize an expression without changing its source offsets.
pub fn parse_expression(source: &str) -> Result<Expr, Vec<Error>> {
    normalize::expression(crate::parse_expression(source))
}
