//! The established Cartan grammar as a syntax-only value.
//!
//! The interpreter returns concrete syntax trees and the printers generate
//! editor tooling from this same value. AST normalization and the additional
//! form checks performed after parsing are outside this module.
//!
//! # Newlines
//!
//! A newline is a token, `_newline`, and not an extra: it separates
//! wherever a comma separates — items, Map entries, brace items,
//! argument lists, rows — at every depth. Two rules join
//! lines instead, and both are stated in the grammar, which the
//! interpreter reads directly and Tree-sitter through the scanner
//! treegram prints from it. **A line that has not finished speaking continues**: after
//! an operator, an opener, `=`, `:=`, `<-` or a keyword an expression
//! follows, the grammar allows newlines, written as `nl()`. **A line
//! that opens with a continuation continues the line above**: an
//! infix operator that may open a line is one token that includes its own
//! leading newlines — `cont("+")` is the pattern `(\n[ \t\r]*)*\+`,
//! read as `"+"` — so the longest match at a line end takes the
//! operator rather than the separator. **A token that only begins an
//! expression never continues the line above**: `not`, `..` and `..=` are
//! no continuation, so `[0..4\n ..8]` keeps its two axes. A range is
//! complete at its operator, `0..` being the open range, so `..` takes no
//! newline after it either. A word operator that may open a line —
//! `with`, `but`, `and`, `or`, `else` — takes one whitespace character
//! after the word in its token, so `without = 2` on a fresh line is still
//! a binding. **`+` and `-` follow the word operators' rule**: followed by
//! whitespace at a line start they continue the line above, so a sum may
//! be written one term to a line; written against their operand they are
//! signs and begin a fresh item, so `[1\n -2\n 3]` keeps its three items
//! and a body may end in `-y`.
//!
//! # What the interpreter alone states
//!
//! A header's expression — a loop's, a conditional's condition and a
//! `match` scrutinee — is parsed without the payload and configuration
//! zones (`without`), so the brace after `fold u := u0`, `for i in space`
//! or `if c` begins its body; tree-sitter
//! states the same preference with `prec.dynamic`. The parser's own
//! diagnostics — the one a missing `=` after a port's name is reported
//! as — stand in `expecting` and `refusing`, each labelled with the
//! syntax-local rule ([`crate::diagnostic::Rule`]) for a host to present.
//! Tree-sitter, which has error
//! recovery of its own, prints the rule without them.

use std::sync::OnceLock;

use crate::diagnostic::{Comprehension, Rule as Stated};
use crate::lexer::{LOCKED, NAMESPACE, PARAM, PERIODIC, WHEN};
use treegram::pattern::{self as p, Pat};
use treegram::*;

/// **The node a namespace item builds**, and the hidden rule its body
/// items take: both are named for the keyword
/// ([`crate::NAMESPACE`]), so a word change carries the node
/// with it. the parser reads these rather than a spelling of
/// its own, and the editors' queries name what they print.
pub fn ns_node() -> &'static str {
    static N: OnceLock<String> = OnceLock::new();
    N.get_or_init(|| format!("{NAMESPACE}_definition")).as_str()
}

fn ns_item() -> &'static str {
    static N: OnceLock<String> = OnceLock::new();
    N.get_or_init(|| format!("_{NAMESPACE}_item")).as_str()
}

/// The grammar, built once.
pub fn grammar() -> &'static Grammar {
    static G: OnceLock<Grammar> = OnceLock::new();
    G.get_or_init(build)
}

/// The grammar as `grammar.js`.
pub fn print() -> String {
    treegram::print(grammar())
}

/// The grammar as Tree-sitter's `grammar.json`, the form `grammar.js`
/// evaluates to and `tree-sitter generate` reads without JavaScript.
pub fn print_json() -> String {
    treegram::print_json(grammar())
}

/// The external scanner Tree-sitter compiles beside the generated
/// parser (`src/scanner.c`), which reads the newline token and the
/// grammar's lookaheads.
pub fn print_scanner() -> String {
    treegram::scanner(grammar()).expect("the grammar reads newlines through a scanner")
}

/// The grammar's lexical layer as a TextMate grammar, for the VS Code
/// extension (`editors/vscode/syntaxes/`): keywords, strings, numbers,
/// comments and operators read off the same value, with `true`,
/// `false` and `none` colored as the constants they are. Structural
/// coloring is the Tree-sitter grammar's, in the editors that read one.
pub fn print_textmate() -> String {
    treegram::textmate(grammar(), "source.cartan", CONSTANTS)
}

/// The word tokens that are values rather than keywords, which every
/// lexical printer colors as constants.
pub(crate) const CONSTANTS: &[&str] = &["true", "false", "none"];

/// The grammar's lexical layer as a Vim syntax file
/// (`editors/vim/syntax/cartan.vim`), read off the same value.
pub fn print_vim() -> String {
    treegram::vim(grammar(), "cartan", CONSTANTS)
}

/// The Vim file that gives a `.cart` document the `cartan` filetype
/// (`editors/vim/ftdetect/cartan.vim`).
pub fn print_vim_ftdetect() -> String {
    treegram::ftdetect("cartan", "cart")
}

/// The grammar's lexical layer as a Sublime Text syntax definition
/// (`editors/sublime/cartan.sublime-syntax`), read off the same value.
pub fn print_sublime() -> String {
    treegram::sublime(grammar(), "source.cartan", "cart", CONSTANTS)
}

/// The grammar's lexical layer as an Emacs major mode. The host supplies
/// its builtin names; syntax has no callable registry.
pub fn print_emacs(builtin_names: &[&str]) -> String {
    treegram::emacs(grammar(), "cartan", "cart", CONSTANTS, builtin_names)
}

// ---- the precedence table ----------------------------------------------

/// `a | b` — the merge: the loosest operator, below the range, so each
/// operand is a whole value.
const MERGE: i32 = 1;
const RANGE: i32 = 2;
const OR: i32 = 3;
const AND: i32 = 4;
const NOT: i32 = 5;
const COMPARE: i32 = 6;
/// `x ?? y` — the presence default: tighter than the
/// comparisons and the Boolean words, looser than arithmetic.
const DEFAULT: i32 = 7;
const ADD: i32 = 8;
const MUL: i32 = 9;
const NEG: i32 = 10;
const POWER: i32 = 11;
/// `with` and `but`: attachment, below the four zones.
const ATTACH: i32 = 12;
/// `key of value` — the component read,
/// above attachment and every arithmetic operator, so its operand is
/// the postfix zone's own: `0 of f(x)` reads the call's component and
/// `0 of v + 1` adds one to the component.
const OF: i32 = 13;
/// The postfix zones — call, subscript, configuration, payload, the
/// argument mark — chaining left.
const POSTFIX: i32 = 14;

// ---- helpers ------------------------------------------------------------

/// Newlines a line that has not finished speaking may hold.
fn nl() -> Rule {
    repeat(sym("_newline"))
}

/// A newline, or a comma: what separates the items of a bracketed run.
fn sep() -> Rule {
    choice(vec![",".into(), sym("_newline")])
}

/// Items separated by commas or newlines, any number of them, with
/// separators allowed before the first and after the last.
fn items(r: Rule) -> Rule {
    seq(vec![
        repeat(sep()),
        optional(seq(vec![
            r.clone(),
            repeat(seq(vec![repeat1(sep()), r])),
            repeat(sep()),
        ])),
    ])
}

/// A local's form, its value read as `value`: a pattern, an optional stated
/// fiber, `:=` and the value.
fn local(value: Rule) -> Rule {
    seq(vec![
        choice(vec![
            seq(vec![
                field("pattern", sym("site_pattern")),
                colon(),
                field("type", sym("type_annotation")),
            ]),
            field("pattern", sym("bare_list_pattern")),
            seq(vec![
                field("pattern", sym("_pattern")),
                optional(seq(vec![colon(), field("type", sym("type_annotation"))])),
            ]),
        ]),
        ":=".into(),
        nl(),
        field("value", value),
    ])
}

/// A write's form, its value read as `value`.
fn write(value: Rule) -> Rule {
    seq(vec![
        field("target", sym("identifier")),
        "<-".into(),
        nl(),
        field("value", value),
    ])
}

/// An expression without a configuration zone of its own, where a colon
/// after the value means something else: a template hole's format, or the
/// next command of a step arm, since a configuration zone's colon may open
/// a line. A configured value is parenthesized or bound above there. One
/// copy serves both.
fn unconfigured() -> Rule {
    without("unconfigured", "_expression", &["config_expression"])
}

/// A braced kind's members, any number of them, separated by commas or
/// newlines, or by a bar with newlines either side, with commas and
/// newlines allowed before the first and after the last. Which of the
/// two a roster writes, and where a `| None` is the absence alternative
/// rather than a separator, source normalization reads. The bar is tried
/// first: the newlines before a bar that opens a line belong to it, and
/// the greedy reading would otherwise end the members at them.
fn roster(r: Rule) -> Rule {
    let separator = choice(vec![seq(vec![nl(), bar(), nl()]), repeat1(sep())]);
    seq(vec![
        repeat(sep()),
        optional(seq(vec![
            r.clone(),
            repeat(seq(vec![separator, r])),
            repeat(sep()),
        ])),
    ])
}

/// Items as [`items`], at least one.
fn items1(r: Rule) -> Rule {
    seq(vec![
        repeat(sep()),
        r.clone(),
        repeat(seq(vec![repeat1(sep()), r])),
        repeat(sep()),
    ])
}

/// Leading newlines, each with the indentation after it.
fn lead(least_one: bool) -> Pat {
    let one = p::seq(vec![Pat::Ch('\n'), p::star(p::class(" \t\r", &[]))]);
    if least_one {
        p::plus(one)
    } else {
        p::star(one)
    }
}

/// An operator that may open a line: one token that includes its
/// leading newlines, read as the operator.
fn cont(op: &str) -> Rule {
    alias(token(Rule::Pat(p::seq(vec![lead(false), p::text(op)]))), op)
}

/// A word operator that may open a line: the keyword on the same line,
/// or one token that includes the newlines, the word, and one whitespace
/// character after it, so that a name opening with the word stays a
/// name.
fn cont_word(op: &str) -> Rule {
    let tok = Rule::Pat(p::seq(vec![
        lead(true),
        p::text(op),
        p::class(" \t\r\n", &[]),
    ]));
    choice(vec![op.into(), alias(token(tok), op)])
}

/// The bar, wherever one stands: between a sum's variants, before an
/// annotation's absence alternative, around a texture's binder and as the
/// merge operator. It is the token that carries its leading newlines, so
/// a line that opens with a bar continues the line above. **Every bar is
/// this one token**, for the reason [`colon`] gives: tree-sitter's lexer
/// reads one token where two match the same text, and a paren or a brace
/// holds a description and a value at once until a later token decides.
fn bar() -> Rule {
    cont("|")
}

fn expr() -> Rule {
    sym("_expression")
}

/// Tree-sitter's lookahead where an operator's operand is optional: it
/// holds where no operand follows, or a brace does, which an operand
/// never opens with there. The interpreter's greedy reading takes the
/// operand wherever one follows.
const NO_OPERAND: &str = "_no_operand";

/// Tree-sitter's lookahead where a comprehension's bare body begins
/// against its header: the next token begins an expression and cannot
/// continue the header's, which is where the interpreter's greedy
/// reading of the header ends.
const OPERAND: &str = "_bare_operand";

/// A loop header's expression: the brace and the colon after it belong
/// to the header.
fn header_expr() -> Rule {
    without(
        "header",
        "_expression",
        &["payload_expression", "config_expression"],
    )
}

/// The colon a brace's three readings share: a Map entry's, a Map
/// pattern's and a local's stated fiber, together with the
/// configuration zone's, which stands on any expression and so on a
/// brace item too. It is the colon that carries its leading newlines,
/// so a configuration zone may open a line. **The four
/// take one token because tree-sitter's lexer reads one token where
/// two match the same text**, and the reading whose rule spells the
/// other token ends at the colon: that is how `c: Real := 2` lost its
/// reading as a local inside a body. Every colon outside a brace — a
/// parameter's, a binding's, a component's — is the plain token, which
/// is what keeps the configuration zone from competing for those.
fn colon() -> Rule {
    cont(":")
}

/// The punctuation that makes a declaration of the name, or of the name
/// and the parameter list, before it: `=` binds, `:=` declares a local,
/// `<-` writes a port and, after a name alone, `:` states a fiber; after
/// a parameter list a colon is a call's configuration zone. It is the
/// whole of `bare_expression`'s exclusion, so each token is held to
/// itself: `==` is the comparison and `::` the namespace separator, and
/// neither declares anything.
fn declares(fiber: bool) -> Rule {
    let mut tokens = vec![
        ":=".into(),
        "<-".into(),
        seq(vec!["=".into(), not_ahead("=")]),
    ];
    if fiber {
        tokens.push(seq(vec![":".into(), not_ahead(":")]));
    }
    choice(tokens)
}

/// The text from here to a `)` on this line — the probe that says a
/// head's parens close. `bare_expression`'s lookahead alone reads it
///: a `(` still open where the line ends is a head the
/// writer is still writing, and the declaration forms, reading the same
/// text, state that the text ran out.
fn closes() -> Rule {
    Rule::Pat(p::seq(vec![
        p::star(p::not_class(")\n", &[])),
        Pat::Ch(')'),
    ]))
}

/// One link of the `:` configuration zone: the colon and the atom
/// after it. The `not_ahead` is the interpreter's lookahead, which
/// tree-sitter, being GLR, prints without: the colon of a `:=` is one
/// character of a local's declaration rather than the opening of a
/// configuration zone, so `c: Real := 2` reads as the annotated local
/// it declares. Without it the reading of
/// `{ c: Real := 2 … }` as a Map takes the colon, and `_config_atom`'s
/// sentence is a hard failure that ends the parse before the reading
/// as a body is tried. Tree-sitter settles the same brace with the
/// `_pattern`/`map_entry` conflicts below.
fn config_link() -> Rule {
    seq(vec![
        field("operator", colon()),
        not_ahead("="),
        field("config", sym("_config_atom")),
    ])
}

/// The `:` configuration chain a header takes before its brace.
fn config_chain() -> Rule {
    repeat(config_link())
}

/// A comprehension's body: braced, or bare where the bare form is
/// unambiguous, its absence stated as
/// [`Stated::ComprehensionBody`]. The braced form takes the higher
/// dynamic precedence for tree-sitter; the interpreter tries it first.
fn comprehension_body() -> Rule {
    expecting(
        choice(vec![
            prec_dynamic(2, field("body", sym("body"))),
            prec_dynamic(
                1,
                seq(vec![
                    // a brace is the braced body's, so a body that fails to
                    // parse is never read again as a bare Map literal
                    not_ahead(choice(vec!["(".into(), "[".into(), "{".into()])),
                    lookahead(OPERAND),
                    field("body", expr()),
                ]),
            ),
        ]),
        Stated::ComprehensionBody.label(),
    )
}

/// The lookahead that tells a parenthesized fiber description from the
/// paren's other readings: a name and `:` opens a product's component
/// or a variant that takes a payload, and a name and `|` opens a
/// variant that takes none.
fn described_ahead() -> Rule {
    choice(vec![
        seq(vec![sym("identifier"), ":".into()]),
        seq(vec![sym("identifier"), bar()]),
    ])
}

/// **The two parenthesized fiber descriptions**: a product's
/// components separated by `,` and a sum's variants
/// separated by `|`. The sum stands first, so a `|` run
/// is never read as a product's components and then refused; a product
/// list reaches the second alternative because a sum states at least
/// two variants, which is what the `|` run after the first one
/// requires. `guard` states the interpreter's lookahead, which the
/// three-way paren reading needs and which tree-sitter, being GLR,
/// prints without. `least_one` states whether the product form takes
/// an empty pair of parens, which the declaration's own sentence then
/// refuses. `refuse` states whether a separator of the other form is
/// refused in its own sentence. That holds where only a description can
/// stand. Where a value can stand too, a comma after a bar is a product
/// value's next component, `(x: a | b, y: c)`, so the description fails
/// quietly and the value is read.
///
/// **Both forms open and close with the separator runs a parenthesized
/// value takes**, so every reading of a paren shares one prefix and
/// tree-sitter defers the choice to the token that decides it. A
/// description may therefore open on the line after its paren and close
/// on a line of its own, and the lookahead stands after the opening run.
fn descriptions(guard: Option<Rule>, least_one: bool, refuse: bool) -> Vec<Rule> {
    let open = || {
        let mut rs = vec!["(".into(), repeat(sep())];
        if let Some(g) = &guard {
            rs.push(ahead(g.clone()));
        }
        rs
    };
    let sum = {
        let mut rs = open();
        rs.push(field("variant", sym("variant")));
        rs.push(repeat1(seq(vec![
            nl(),
            bar(),
            nl(),
            field("variant", sym("variant")),
        ])));
        if refuse {
            rs.push(refusing(",", Stated::MixedSeparators.label()));
        }
        rs.push(repeat(sep()));
        rs.push(")".into());
        seq(rs)
    };
    let product = {
        let component = || field("component", sym("component"));
        // `items` and `items1`, their opening run stated above
        let comps = seq(vec![
            component(),
            repeat(seq(vec![repeat1(sep()), component()])),
            repeat(sep()),
        ]);
        let mut rs = open();
        rs.push(match least_one {
            true => comps,
            false => optional(comps),
        });
        if refuse {
            rs.push(refusing(bar(), Stated::MixedSeparators.label()));
        }
        rs.push(")".into());
        seq(rs)
    };
    vec![sum, product]
}

/// **An axis open at one end or both**: `..`, `..e`,
/// `..=e` and `s..`, its ends read by `end`. A start and the operator
/// open a range too, and the range takes the end where one follows:
/// the open form stands where none does, so it yields to the range.
fn open_range(range_op: &Rule, end: fn() -> Rule, start: fn(Rule) -> Rule, prec: i32) -> Rule {
    choice(vec![
        // `..` and `..e` are the full range's and the range to's spelling
        // too, and where both stand the open axis is the reading, as the
        // order of the alternatives that hold it makes it for the
        // interpreter; the end reads as the range to's does
        prec_dynamic(
            1,
            prec_right(
                prec,
                seq(vec![
                    // Only probe the rooted expression at a possible periodic
                    // prefix. Probing other expressions can memoize matches
                    // before diagnostics are recorded.
                    not_ahead_soft(seq(vec![ahead(".."), sym("periodic_range")])),
                    field("operator", range_op.clone()),
                    choice(vec![
                        seq(vec![not_ahead("{"), field("end", end())]),
                        lookahead(NO_OPERAND),
                    ]),
                ]),
            ),
        ),
        start(seq(vec![
            field("start", end()),
            field("operator", range_op.clone()),
            lookahead(NO_OPERAND),
        ])),
    ])
}

/// The header word `word` spells.
fn comprehension_word(word: &str) -> Comprehension {
    match word {
        "for" => Comprehension::For,
        _ => Comprehension::Each,
    }
}

/// `for` and `each` share one header, clause for clause
///.
fn comprehension(word: &str, doc: &str) -> Def {
    def(
        &format!("{word}_expression"),
        doc,
        seq(vec![
            word.into(),
            nl(),
            field("binders", sym("binder_list")),
            expecting(
                "in",
                Stated::ComprehensionIn(comprehension_word(word)).label(),
            ),
            nl(),
            field(
                if word == "for" { "space" } else { "collection" },
                choice(vec![sym("header_open_range"), header_expr()]),
            ),
            comprehension_body(),
        ]),
    )
}

// ---- the grammar --------------------------------------------------------

fn build() -> Grammar {
    let word = p::seq(vec![
        p::class("_", &[('A', 'Z'), ('a', 'z')]),
        p::star(p::class("_", &[('A', 'Z'), ('a', 'z'), ('0', '9')])),
    ]);
    let digits = p::seq(vec![
        p::class("", &[('0', '9')]),
        p::star(p::class("_", &[('0', '9')])),
    ]);
    let number = token(seq(vec![
        digits.clone().into(),
        optional(Rule::Pat(p::seq(vec![Pat::Ch('.'), digits]))),
        optional(Rule::Pat(p::seq(vec![
            p::class("eE", &[]),
            p::opt(p::class("+-", &[])),
            p::plus(p::class("", &[('0', '9')])),
        ]))),
    ]));
    let string = token(seq(vec![
        "\"".into(),
        repeat(choice(vec![
            Rule::Pat(p::not_class("\"\\\n", &[])),
            Rule::Pat(p::seq(vec![Pat::Ch('\\'), Pat::Any])),
        ])),
        "\"".into(),
    ]));
    let triple_content = p::plus(p::alt(vec![
        p::not_class("\"", &[]),
        p::seq(vec![Pat::Ch('"'), p::not_class("\"", &[])]),
        p::seq(vec![Pat::Ch('"'), Pat::Ch('"'), p::not_class("\"", &[])]),
    ]));

    let compare = choice(vec![
        cont("=="),
        cont("!="),
        cont("<="),
        cont(">="),
        cont("<"),
        cont(">"),
    ]);
    // a range operator begins an expression too (`..e`), so it is no
    // continuation: a line opening with it is a fresh item
    let range_op = choice(vec!["..=".into(), "..".into()]);

    Grammar {
        name: "cartan".into(),
        newline: Some("_newline".into()),
        lookaheads: vec![
            Lookahead {
                name: NO_OPERAND.into(),
                holds: Holds::NoOperand {
                    operand: "_expression".into(),
                    or_before: vec!["{".into()],
                },
            },
            Lookahead {
                name: OPERAND.into(),
                holds: Holds::Operand {
                    operand: "_expression".into(),
                    except: vec!["(".into(), "[".into(), "{".into()],
                },
            },
        ],
        doc: "tree-sitter-cartan — a grammar for cartan documents (`.cart`).\n\
              \n\
              **This file is generated.** The standalone `cartan-syntax` crate\n\
              prints it from `src/grammar.rs`, the same grammar its concrete\n\
              syntax parser reads directly; edit that Rust source. The crate's\n\
              tests generate the parser from the same value and compare its\n\
              trees with the interpreter's on one-line fixtures, which is\n\
              evidence of agreement on those fixtures and no more.\n\
              \n\
              An item is a binding, a port, a function,\n\
              an update block, a use, or a bare expression standing alone — which is\n\
              the spelling of `main = expr` — and every composite expression reads in four\n\
              zones — `head(constitutive) : config { payload } with control`\n\
              — in that fixed order and any number of turns.\n\
              \n\
              A newline is a token here, and separates wherever a comma does,\n\
              at every depth. A line continues where it has not finished\n\
              speaking — after an operator, an opener or a keyword wanting an\n\
              expression, newlines are allowed — and a line opening with an\n\
              infix operator continues the line above. The external scanner,\n\
              `src/scanner.c`, reads both rules: it returns a newline only\n\
              where the parser can take a separator and the next line opens\n\
              with no continuation, and the newline is whitespace elsewhere.\n\
              A token that only begins an expression is no continuation, so\n\
              `[0..4\\n ..8]` keeps its two axes. A word operator opening a\n\
              line — `with`, `but`, `and`, `or` — continues it only with\n\
              whitespace after the word, which is what keeps `without = 2` on\n\
              a fresh line a binding, and `+` and `-` do the same: `+ b` opening\n\
              a line continues a sum, while `-2` written against its operand\n\
              begins a fresh item, so `[1\\n -2\\n 3]` keeps its three items."
            .into(),
        extras: vec![Rule::Pat(p::plus(p::class(" \t\r", &[]))), sym("comment")],
        word: Some("identifier".into()),
        // the four the grammar needs. A braced body is reachable twice
        // wherever `comprehension_body` stands — as the rule's own
        // `body` field and as the expression a bare body is — and the
        // higher dynamic precedence on the braced form settles it.
        conflicts: vec![
            // A texture's body is either a braced body or an expression,
            // and the closing paren can share a newline with the caller.
            vec!["texture_expression".into(), "_expression".into()],
            // an open range's end may be a brace in the text, and the
            // header's body is one too: the interpreter reads no brace
            // there, and the parse that leaves the header a body stands.
            // The header's open axis, `3..` and `..e`, is spelled as the
            // range from and the range to of the header's expression (the
            // `header` exclusion copy); the open axis's dynamic precedence
            // keeps it
            vec!["range_from_header".into(), "header_open_range".into()],
            vec!["range_to_header".into(), "header_open_range".into()],
            // `: name` may end there or continue into `(args)` or `[i]`,
            // and which it is shows only at the token after the name; the
            // dynamic precedence on the call and the index settles it
            vec!["_config_atom".into(), "_expression".into()],
            // a brace item opens the same way as a pattern and as an
            // expression, and the `:=` is what tells a local from a bare
            // item: the three parenthesized patterns are spelled exactly
            // as the values they mirror
            vec!["_expression".into(), "_pattern".into()],
            // a brace opens a Map literal, a body and a Map pattern
            // alike, and a bare name inside opens an item, an entry
            // and a key at once: the `:=` after the closing brace is
            // what tells the pattern from the two values
            vec!["_expression".into(), "map_sub_pattern".into()],
            // a bare run of names opening a brace (T:78) reads as a body's
            // item, a local's bare list pattern and a Map pattern's
            // entries at once, and the `:=` after the run, or the `}`
            // closing a Map pattern, is what tells the three apart
            vec!["_expression".into(), "_pattern".into(), "map_sub_pattern".into()],
            // a top-level item opening `f(x` is a definition's parameters
            // or, through a bare run's first position, a constructor
            // pattern, and the `=` or the `,` after the parens decides
            vec!["parameter".into(), "constructor_pattern".into()],
            // a component read's key opens the way an expression opens
            // — a name, a number, a parenthesized run of numbers — and
            // the `of` after it is what tells the two apart
            //
            vec!["_expression".into(), "component_key".into()],
            // a `Mat` entry's key in a product, `((0, 1): v)`, opens the
            // way a component read's key and a grouping open
            vec!["_expression".into(), "component_key".into(), "position_pair".into()],
            // a fiber description as a constructor head opens the way a
            // named-parens pattern and a product value open — a name, a
            // colon, a name — and what follows the closing paren is what
            // tells the three apart
            vec!["fiber_type".into(), "_pattern".into()],
            vec!["fiber_type".into(), "_expression".into()],
            vec!["fiber_type".into(), "_expression".into(), "_pattern".into()],
            // a brace item and a Map entry open alike — a name, a colon,
            // a name — and the `:=` after the fiber is what tells the
            // annotated local from the entry
            vec!["_expression".into(), "_pattern".into(), "map_entry".into()],
            vec![
                "_expression".into(),
                "_pattern".into(),
                "map_sub_pattern".into(),
                "map_entry".into(),
            ],
            // inside a head's parens a name and a tight colon opens a
            // parameter and a sum fiber's variant argument alike, and
            // what follows decides. The two meet only where a
            // definition's head and a call's are read at once, which is
            // what an item standing on a bare call asks for
            vec!["variant_argument".into(), "_pattern".into()],
            // `..e` standing alone in a List or a subscript is the range
            // to and an open axis alike; the open axis's dynamic
            // precedence keeps it
            vec!["range_to".into(), "open_range".into()],
            // a name after a Map entry opens the next entry and a brace
            // item's expression alike, and the colon of the entry and
            // of the configuration zone is spelled alike
            vec!["_expression".into(), "map_entry".into()],
            // an annotation's parens open a fiber and a function's
            // signature alike, and the `->` after them decides
            vec!["fiber_type".into(), "signature_type".into()],
            // a name in an annotation's parens is a payload-free variant
            // and a fiber alike, and the `|` after it decides
            vec!["variant".into(), "fiber_type".into()],
            // a name and a bar in a value's parens open a sum's variants
            // and a merge alike, `(A | B)(B)` and `(a | b)`, and whether
            // arguments follow the closing paren decides
            vec!["variant".into(), "_expression".into()],
            // where a paren holds a stated kind and a value at once, a
            // bare name opening a brace is a braced kind's member, a body's
            // item, a local's pattern and a Map pattern's key alike, and
            // the tokens after the brace decide: before a `,` all four,
            // before the `}` three, before a bar a braced Sum's variant and
            // a merge's operand, and in the nested parens and loop headers
            // that read fewer of them, the readings they keep
            vec![
                "kind_member".into(),
                "_expression".into(),
                "_pattern".into(),
                "map_sub_pattern".into(),
            ],
            vec!["kind_member".into(), "_expression".into(), "map_sub_pattern".into()],
            vec!["kind_member".into(), "_expression".into()],
            vec!["kind_member".into(), "_expression".into(), "_pattern".into()],
            vec!["kind_member".into(), "map_sub_pattern".into()],
            // a bar after a braced member's type opens a one-argument
            // signature's absent argument, `f: Int|None -> Int`, or the next
            // member, and the arrow after the alternative, or its absence,
            // is what decides; only one reading survives it
            vec!["member_type".into()],
        ],
        brackets: vec![
            ("(".into(), ")".into()),
            ("[".into(), "]".into()),
            ("{".into(), "}".into()),
        ],
        rules: vec![
            def(
                "source_file",
                "items separated by newlines alone; an item that does not parse \
                 becomes an error node that ends at a line's end after its \
                 diagnostic, where its brackets are closed or the next line \
                 starts no further in than it, and the next item is read",
                seq(vec![
                    nl(),
                    optional(seq(vec![
                        sym("_item_line"),
                        repeat(seq(vec![repeat1(sym("_newline")), sym("_item_line")])),
                        nl(),
                    ])),
                ]),
            ),
            def("_newline", "", Rule::Pat(Pat::Ch('\n'))),
            def(
                "comment",
                "",
                token(seq(vec!["#".into(), Rule::Pat(p::star(p::not_class("\n", &[])))])),
            ),
            def(
                "_item_line",
                "",
                recover(
                    seq(vec![
                        sym("_item"),
                        expecting(
                            choice(vec![ahead(sym("_newline")), not_ahead(Rule::Pat(p::not_class("", &[])))]),
                            Stated::ItemEnd.label(),
                        ),
                    ]),
                    sym("_newline"),
                ),
            ),
            def(
                "_item",
                "",
                choice(vec![
                    sym("doc_declaration"),
                    sym("use_declaration"),
                    sym(ns_node()),
                    sym("port_declaration"),
                    sym("fiber_declaration"),
                    sym("kind_declaration"),
                    sym("protocol_declaration"),
                    sym("step_block"),
                    sym("init_block"),
                    sym("run_block"),
                    // the bare expression stands above the three items
                    // whose heads it shares because each of those states
                    // a sentence at its `=` rather than failing back to a
                    // later alternative; its own lookahead — the head of a
                    // binding, a definition or a pattern refused before
                    // it, a newline or the end of the text required after
                    // it — is what keeps every one of them the item it is
                    //
                    sym("bare_expression"),
                    sym("pattern_binding"),
                    sym("function_definition"),
                    sym("binding"),
                ]),
            ),
            // ---- items -------------------------------------------------
            def(
                "doc_declaration",
                "`\"\"\"prose\"\"\"` standing alone — a doc string. It\n\
                 is a declaration rather than a binding: no name, no node in the\n\
                 graph, no part in evaluation. Standing first it is the document's\n\
                 prose; standing above a binding, a function, a fiber or a struct\n\
                 it is that declaration's prose. Which one it is is positional, so\n\
                 the grammar accepts the literal as an item anywhere and the source\n\
                 tree places it, refusing one standing above anything else.\n\
                 \n\
                 A triple string is an expression too, so a document's first line\n\
                 could be read as the bare item `main = \"\"\"prose\"\"\"`\n\
                ; the precedence here is the statement that a\n\
                 triple string standing alone as an item is the prose, and the\n\
                 interpreter, reading the alternatives in order, states the same\n\
                 by taking this one first.",
                prec(1, field("text", sym("triple_string"))),
            ),
            def(
                "use_declaration",
                "`use \"fig.cart\" as fig`, `use \"fig.cart\"::{panel}`, `use std::*`,\n\
                 `use std::{slider}`, `use std::slider` and `use \"hydro.cart\" as\n\
                 ideal with (pressure: ideal_gas)` — the one line that brings\n\
                 another document's names here.\n\
                 \n\
                 **The head is a quoted path or a bare namespace name**, and the\n\
                 absence of quotes is the whole of the difference: a path names a\n\
                 file, a bare name a namespace the language knows, `std` among\n\
                 them. **What follows either head is the same**: `as` binds the\n\
                 namespace under a name of the caller's choosing, `::*`, `::{a,\n\
                 b}` and `::a` import names into this document's own scope, and\n\
                 a `with (…)` clause states the argument each of an instantiated\n\
                 namespace's holes takes. Where `as` is absent a file's stem is\n\
                 the namespace's name.\n\
                 \n\
                 That a line states at most one of `as` and an import list, and\n\
                 which combinations a namespace head admits, a later analysis stage states.",
                seq(vec![
                    "use".into(),
                    expecting(
                        choice(vec![
                            field("path", sym("string")),
                            field("namespace", sym("identifier")),
                        ]),
                        Stated::UseHead.label(),
                    ),
                    optional(seq(vec![
                        "::".into(),
                        expecting(
                            field("imports", sym("import_list")),
                            Stated::UseImports.label(),
                        ),
                    ])),
                    optional(seq(vec![
                        "as".into(),
                        expecting(
                            field("alias", sym("identifier")),
                            Stated::UseAlias.label(),
                        ),
                    ])),
                    optional(field("holes", sym("with_clause"))),
                ]),
            ),
            def(
                "import_list",
                "`::*`, `::{lighter, slider}` and `::slider` — what a `use` line\n\
                 takes into this document's own scope. The star\n\
                 imports every public name of the namespace and the braced list\n\
                 the names it writes; a bare name is exactly the one-name list,\n\
                 so `use std::slider` and `use std::{slider}` are one line. An\n\
                 imported name that collides with a binding of this document is\n\
                 refused at the `use` line, by name.",
                choice(vec![
                    "*".into(),
                    seq(vec!["{".into(), items1(field("name", sym("identifier"))), "}".into()]),
                    field("name", sym("identifier")),
                ]),
            ),
            def(
                "with_clause",
                "`with (pressure: ideal_gas)` — the arguments an instantiated\n\
                 namespace's holes take: one binding per hole the\n\
                 head declares, the hole's name and the expression this document\n\
                 hands it. `with` is the control zone's word in expression\n\
                 position, and in a `use` line, where no expression stands, it is\n\
                 this clause and nothing else. That every hole is bound exactly\n\
                 once and that each argument fits the shape its hole declares,\n\
                 a later analysis stage states.",
                seq(vec![
                    "with".into(),
                    expecting(
                        "(",
                        Stated::WithHoles.label(),
                    ),
                    items1(sym("hole_binding")),
                    ")".into(),
                ]),
            ),
            def(
                "hole_binding",
                "",
                seq(vec![
                    field("name", sym("identifier")),
                    expecting(":", Stated::HoleArgument.label()),
                    nl(),
                    field("value", expr()),
                ]),
            ),
            def(
                ns_node(),
                &format!(
                    "`{NAMESPACE} hydro(pressure(rho: Real): Real) {{ … }}` — a unit\n\
                     written inside a document: a body of items whose\n\
                     holes the instantiating `use` line fills. A document holding\n\
                     no `{NAMESPACE}` item is one named by its file stem, so every\n\
                     `use` line in the corpus keeps its reading.\n\
                     \n\
                     **It holds values, functions and fibers alone.** A port, an\n\
                     update block and a `use` line are the document's, not its: a\n\
                     durable port declared inside one instantiated twice would\n\
                     have one declaring line reachable through two names, and no\n\
                     atomic multi-file rename makes those two writes one (A7,\n\
                     A3). One that needs a port takes it as a hole."
                ),
                seq(vec![
                    NAMESPACE.into(),
                    expecting(
                        field("name", sym("identifier")),
                        Stated::NamespaceName.label(),
                    ),
                    expecting(
                        field("holes", sym("hole_list")),
                        Stated::NamespaceHoles.label(),
                    ),
                    expecting(
                        "{",
                        Stated::NamespaceBrace.label(),
                    ),
                    items(sym(ns_item())),
                    "}".into(),
                ]),
            ),
            def("hole_list", "", seq(vec!["(".into(), items(sym("hole")), ")".into()])),
            def(
                "hole",
                "`gamma: Real` and `pressure(rho: Real): Real` — one hole of a\n\
                 namespace head: the name the body reads, and\n\
                 the shape whatever fills it must take. A plain name states the\n\
                 fiber its value takes, and a parenthesized parameter list states\n\
                 a function's shape, the fiber after the parens being the one the\n\
                 result takes. The parameter list is the declaration's own\n\
                , so a hole's parameters are written the way a\n\
                 function's are.\n\
                 \n\
                 A hole a value fills may state a default, `gamma: Real = 5.0 /\n\
                 3.0`, and a `use` line leaving that hole unbound takes it. That a\n\
                 function-shaped hole states none — a default there would be a\n\
                 function value, and the function space is first-order — the\n\
                 lowering states.",
                seq(vec![
                    field("name", sym("identifier")),
                    optional(field("parameters", sym("parameter_list"))),
                    expecting(
                        ":",
                        Stated::HoleFiber.label(),
                    ),
                    field("type", sym("type_annotation")),
                    optional(seq(vec!["=".into(), nl(), field("default", expr())])),
                ]),
            ),
            def(
                ns_item(),
                "",
                seq(vec![
                    refusing(
                        choice(vec![
                            "use".into(),
                            PARAM.into(),
                            "state".into(),
                            "step".into(),
                            "init".into(),
                            "run".into(),
                        ]),
                        Stated::NamespaceItem.label(),
                    ),
                    choice(vec![
                        sym("doc_declaration"),
                        sym("fiber_declaration"),
                        sym("pattern_binding"),
                        sym("function_definition"),
                        sym("binding"),
                    ]),
                ]),
            ),
            def(
                "port_declaration",
                "`param name = expr` / `state name: T = expr` — a `param` belongs\n\
                 to the text and always holds its value; a `state` belongs to the\n\
                 run. A port states an optional fiber after `:`,\n\
                 `state x: Vector<Real, 2>|None = vec(0, 0)`, and its value is\n\
                 held to it. **A `state` that states its fiber may leave its\n\
                 default out**, `state cons: Array<Conserved, 1>`, and an `init`\n\
                 block writes its initial value; one stating neither is not\n\
                 written.\n\
                 \n\
                 **A parenthetical after the declaration states when the state is\n\
                 locked**: `state res: Int = 100 (locked when\n\
                 physics != none)`. It belongs to a `state`: a `param` is fixed\n\
                 over a run, so a lock has nothing to guard there.",
                {
                    let typed = || optional(seq(vec![":".into(), field("type", sym("type_annotation"))]));
                    let value = || {
                        vec![
                            expecting("=", Stated::PortValue.label()),
                            nl(),
                            field("value", expr()),
                        ]
                    };
                    let mut param = vec![field("kind", PARAM), field("name", sym("identifier")), typed()];
                    param.extend(value());
                    let state = seq(vec![
                        field("kind", "state"),
                        field("name", sym("identifier")),
                        choice(vec![
                            seq(vec![
                                ":".into(),
                                field("type", sym("type_annotation")),
                                optional(seq(vec!["=".into(), nl(), field("value", expr())])),
                            ]),
                            seq(value()),
                        ]),
                        optional(field("lock", sym("lock_clause"))),
                    ]);
                    choice(vec![seq(param), state])
                },
            ),
            def(
                "lock_clause",
                "`(locked when physics != none)` — the parenthetical a `state`\n\
                 writes after its declaration to state the condition under which\n\
                 it is locked. The condition is an ordinary Bool\n\
                 expression of the document, elaborated into the graph like any\n\
                 other and read live, so a lock states itself at the declaration\n\
                 rather than being inferred from what a run did.\n\
                 \n\
                 **Inside its parens the clause breaks where it likes**, as any\n\
                 bracketed run does. The `(` stands on the declaration's line: a line\n\
                 opening with `(` begins an item, since a paren can begin an\n\
                 expression and so never continues the line above.",
                seq(vec![
                    "(".into(),
                    nl(),
                    LOCKED.into(),
                    nl(),
                    expecting(
                        WHEN,
                        Stated::LockCondition.label(),
                    ),
                    nl(),
                    expecting(
                        field("condition", expr()),
                        Stated::LockCondition.label(),
                    ),
                    nl(),
                    ")".into(),
                ]),
            ),
            def(
                "fiber_declaration",
                "`fiber Cons = (D: Real, S: Vector<Real, 2>, tau: Real)` and\n\
                 `fiber Shape = (A: Real | B: Vector<Real, 3>)` — a fiber\n\
                 declaration: a product's components separated by `,`\n\
                , a sum's variants separated by `|`\n\
                , each a name and a fiber type inside the named\n\
                 parens the value form already uses — a variant written as a\n\
                 bare name taking no payload, so `fiber Mode = (Binary |\n\
                 Single)` is an enumeration. A product states at least one\n\
                 component and a sum at least two variants, and no name twice,\n\
                 which a later analysis stage states. `fiber Cell<k> = (at: [Int; k],\n\
                 v: Vector<Real, k>)` names a width parameter after the name,\n\
                 which the component fibers read.\n\
                 \n\
                 **A fiber's field kinds determine its algebra**, which a later\n\
                 analysis stage states; the declaration writes no algebra word.",
                seq(vec![
                    "fiber".into(),
                    field("name", sym("identifier")),
                    optional(seq(vec!["<".into(), field("param", sym("identifier")), ">".into()])),
                    expecting("=", Stated::FiberDeclares.label()),
                    expecting(choice(descriptions(None, false, true)), Stated::FiberDeclares.label()),
                ]),
            ),
            def(
                "kind_declaration",
                "`kind State = { iter: Int, time: Real, cons: Array<Conserved, 2> }`\n\
                 and `kind Outcome = { ok: Int | retry }` — a name for a braced\n\
                 kind, a struct's entries or a Sum's variants, standing wherever\n\
                 a type annotation stands. It is a declaration and no node: a\n\
                 document that states one shape at several binding sites writes\n\
                 the braces once.\n\
                 \n\
                 **It is an alias.** Braces build a struct and parens build a\n\
                 fiber, so a struct's alias has no call form and `State(…)`\n\
                 refuses, naming the brace literal that builds one; a Sum's alias\n\
                 heads its constructors, `Outcome(ok: 1)` and `Outcome(retry)`, as\n\
                 a sum fiber's does.",
                seq(vec![
                    "kind".into(),
                    expecting(field("name", sym("identifier")), Stated::KindName.label()),
                    expecting("=", Stated::KindEquals.label()),
                    expecting(field("roster", sym("kind_type")), Stated::KindRoster.label()),
                ]),
            ),
            def(
                "kind_type",
                "`{ iter: Int, cons: Array<Conserved, 2> }` and `{ ok: Int | retry }`\n\
                 — a braced kind written where a type stands: a struct's entries,\n\
                 separated by `,` or a newline, or a Sum's variants, separated by\n\
                 `|`. Each member is a bare name and, where it holds one, the\n\
                 kind it holds, in the order the text writes them. A struct is\n\
                 the Map literal read backwards, as the brace pattern is, and\n\
                 both forms nest.\n\
                 \n\
                 **Parens describe a fiber and braces a general kind.** A fiber\n\
                 is plain old data at a site, and a struct or a braced Sum holds\n\
                 whole values, an Array among them, so the bracket tells the two\n\
                 apart even where every member is a fiber; that a braced kind is\n\
                 refused wherever a fiber is required, a later analysis stage\n\
                 states.\n\
                 \n\
                 **`| None` is the absence alternative of the member before it**,\n\
                 never a variant: `{ y: Real | None }` is a struct whose entry may\n\
                 be absent, and `{ ok: Int | None | retry }` a Sum whose `ok`\n\
                 payload may be. `None` is a name like any other here, so the\n\
                 roster is one run of members and separators, and source\n\
                 normalization reads each `| None`, states which form the roster\n\
                 is, and refuses one that writes both separators.",
                seq(vec!["{".into(), roster(field("member", sym("kind_member"))), "}".into()]),
            ),
            def(
                "kind_member",
                "`iter: Int`, `ok: Int` and `retry` — one member of a braced kind:\n\
                 its name, and the kind it holds where it holds one. A struct's\n\
                 entry states its kind; a Sum's variant written as a bare name\n\
                 takes no payload. An entry may state a function signature in\n\
                 place of a kind, `pressure: (Real, Real) -> Real`, which makes\n\
                 the struct type a protocol: what is required of a struct that\n\
                 holds functions. That a struct states at least one entry and no\n\
                 key twice, and a Sum no variant twice, a later analysis stage\n\
                 states.",
                seq(vec![
                    field("name", sym("identifier")),
                    optional(seq(vec![":".into(), field("type", sym("member_type"))])),
                ]),
            ),
            def(
                "member_type",
                "The kind a braced member holds: a type or a function signature,\n\
                 as `type_annotation` writes them, without its absence\n\
                 alternative, which the roster reads as `| None` after the member.\n\
                 A signature keeps its own: `f: Int|None -> Int` takes an argument\n\
                 that may be absent, and `f: Cons -> Real | None` returns one.",
                choice(vec![
                    sym("signature_type"),
                    // the arrow after the alternative is what tells the
                    // bar of a one-argument signature's absent argument
                    // from the bar between two members
                    seq(vec![
                        sym("fiber_type"),
                        bar(),
                        field("alternative", sym("fiber_type")),
                        field("arrow", "->"),
                        field("result", sym("type_annotation")),
                    ]),
                    seq(vec![
                        sym("fiber_type"),
                        optional(seq(vec![
                            field("arrow", "->"),
                            field("result", sym("type_annotation")),
                        ])),
                    ]),
                ]),
            ),
            def(
                "protocol_declaration",
                "`protocol Physics = { pressure: Cons -> Real, flux: (Cons, Cons) -> Flux }`\n\
                 and `protocol Riemann = (Cons, Cons) -> Cons` — a name for what\n\
                 a parameter requires of a function, or of a struct that holds\n\
                 functions.\n\
                 \n\
                 **It is an alias, as a named fiber is.** Wherever the name\n\
                 stands, what it names may be written in its place, and the name\n\
                 carries no identity of its own.",
                seq(vec![
                    "protocol".into(),
                    field("name", sym("identifier")),
                    "=".into(),
                    field("type", sym("type_annotation")),
                ]),
            ),
            def(
                "component",
                "",
                seq(vec![
                    field("name", sym("identifier")),
                    expecting(":", Stated::ComponentType.label()),
                    field("type", sym("fiber_type")),
                ]),
            ),
            def(
                "variant",
                "`A: Real` and `Binary` — one variant of a sum fiber\n\
                : its name, and the fiber its payload takes where\n\
                 it takes one. **A variant written as a bare name takes no\n\
                 payload**, so `(Binary | Single)` is an enumeration and\n\
                 `(Point | Segment: Real)` mixes the two forms.",
                seq(vec![
                    field("name", sym("identifier")),
                    optional(seq(vec![":".into(), field("type", sym("fiber_type"))])),
                ]),
            ),
            def(
                "fiber_type",
                "A fiber type: a name with optional `<…>` arguments, types or\n\
                 widths — `Real`, `Vector<Real, 2>`, `Mat<3, 3>`, a static list\n\
                 kind `[Int; 2]` (`static_list_type`), a type taking the\n\
                 absence alternative, `List<Real|None>`, where a later analysis stage admits\n\
                 an entry that may be absent — or a product's\n\
                 components or a sum's variants stated in the open, either of\n\
                 which stands wherever an alias does.\n\
                 **The name is qualified where a call head's\n\
                 is**, `orbit::Binary` naming a used document's\n\
                 fiber. The lookahead before the components is the\n\
                 interpreter's alone, as `described_head`'s is: a `component`\n\
                 states its own sentence for a missing `:`, and the parenthesized\n\
                 description is one of three readings of a paren, so the sentence\n\
                 waits until the colon says the reading is this one.",
                choice({
                    let guard = choice(vec![described_ahead(), ")".into()]);
                    let mut rs = descriptions(Some(guard), false, true);
                    // the brace form reaches every place a type stands,
                    // so a braced kind written where a fiber is required
                    // refuses in one sentence at a later analysis stage rather
                    // than as a parse error at each of them
                    rs.push(field("roster", sym("kind_type")));
                    rs.push(field("list", sym("static_list_type")));
                    rs.push(seq(vec![
                        field("name", choice(vec![sym("qualified_identifier"), sym("identifier")])),
                        optional(seq(vec![
                            "<".into(),
                            items(choice(vec![sym("type_annotation"), sym("number")])),
                            ">".into(),
                        ])),
                    ]));
                    rs
                }),
            ),
            def(
                "static_list_type",
                "`[Int; 2]` and `[Int, Real]` — a static list kind:\n\
                 the repeated form states one entry kind and a width — a number, a\n\
                 declaration's width parameter, or `_` for any — and the concrete\n\
                 form one kind per position, at least one, which is sugar for the\n\
                 repeated form where its entries agree. The brackets are positional\n\
                 as a List literal's are, and the length is a fact of the kind.",
                // one line, as a kind is written: a newline after the
                // `[` would leave a List literal and this form one
                // reading of the same text inside a parenthesized
                // description
                choice(vec![
                    seq(vec![
                        "[".into(),
                        field("item", sym("fiber_type")),
                        ";".into(),
                        field("width", choice(vec![sym("number"), sym("identifier")])),
                        "]".into(),
                    ]),
                    seq(vec![
                        "[".into(),
                        field("item", sym("fiber_type")),
                        repeat(seq(vec![",".into(), field("item", sym("fiber_type"))])),
                        "]".into(),
                    ]),
                ]),
            ),
            def(
                "binding",
                "`name = expr`, and `name: Real = expr` where the binding states\n\
                 the fiber its value takes.",
                seq(vec![
                    field("name", sym("identifier")),
                    optional(seq(vec![":".into(), field("type", sym("type_annotation"))])),
                    expecting("=", Stated::BindingValue.label()),
                    nl(),
                    field("value", expr()),
                ]),
            ),
            def(
                "bare_expression",
                "`plot`, `3.0 * x`, `canvas2d { … } with nav(xr)` standing alone\n\
                 as an item — **the spelling of `main = expr`**.\n\
                 Any expression stands here, over as many\n\
                 continuation lines as it takes, and the item ends where the\n\
                 line does. A later analysis stage supplies the name `main` and the item\n\
                 reaches the elaborator as the binding it spells, so a document\n\
                 writing both refuses where two `main` bindings refuse. A\n\
                 namespace body holds no such item: it declares no endpoint.\n\
                 \n\
                 **The lookahead is what leaves every declaration the form it\n\
                 is**: an identifier followed by `=`, `:`, `:=` or `<-`, and an\n\
                 identifier followed by a parenthesized parameter list and then\n\
                 `=`, `:=` or `<-`, are the binding, the local, the write and the\n\
                 function definition, and a parenthesized or braced pattern\n\
                 followed by `=` is the top-level pattern; this item refuses\n\
                 them all before reading a word. What is left is exactly the\n\
                 bare expression: an identifier that runs on into a call's\n\
                 arguments, a `with`, a brace, a `.`, an operator or the line's\n\
                 end. A head whose parens the writer has not closed on the line\n\
                 stands out too, since the declaration forms read the same text\n\
                 and their own miss reports it as text run out. The lookahead\n\
                 is the interpreter's, which tree-sitter, being GLR, prints\n\
                 without: there the declaration's own `=` is what decides, and\n\
                 the two readings run together until it — `parameter_list`\n\
                 taking the immediate `(` is what carries the definition's\n\
                 reading that far, and `doc_declaration`'s precedence is what\n\
                 keeps a triple string standing alone the prose it is.",
                seq(vec![
                    not_ahead(choice(vec![
                        seq(vec![sym("identifier"), declares(true)]),
                        // the open head stands before the reading that
                        // parses the parens, so a `(` the writer has
                        // not closed leaves the declaration forms to
                        // read the text — and to state, at the end of
                        // it, that the text ran out
                        seq(vec![sym("identifier"), immediate("("), not_ahead(closes())]),
                        seq(vec![sym("identifier"), sym("parameter_list"), declares(false)]),
                        seq(vec![
                            choice(vec![sym("named_pattern"), sym("map_pattern")]),
                            declares(true),
                        ]),
                    ])),
                    field("value", expr()),
                    choice(vec![
                        ahead(sym("_newline")),
                        not_ahead(Rule::Pat(p::not_class("", &[]))),
                    ]),
                ]),
            ),
            def(
                "pattern_binding",
                "`(D: D) = U`, `[i, j] = s` and `{ rho, vel } = m` — a top-level\n\
                 pattern item: each name the pattern binds is a\n\
                 document name holding that component, exported through a `use`\n\
                 alias as any other document name is, and a field of products\n\
                 binds its component fields. The parenthesized patterns and the\n\
                 braced one open where no other item does. The constructor form\n\
                 `Cons(D, S, tau) = U` is written the way a function definition\n\
                 is, and elaboration tells the two apart by what the head names.\n\
                 A bare run, `a, b = t`, is `[a, b] = t` (T:78); it stands first,\n\
                 so `[a, b], c = t` is one run rather than a bracket missing its\n\
                 `=`, and a top-level comma separates no items.",
                seq(vec![
                    field(
                        "pattern",
                        choice(vec![
                            sym("bare_list_pattern"),
                            sym("named_pattern"),
                            sym("list_pattern"),
                            sym("map_pattern"),
                        ]),
                    ),
                    expecting("=", Stated::PatternValue.label()),
                    nl(),
                    field("value", expr()),
                ]),
            ),
            def(
                "function_definition",
                "`name(params) = expr` — a transparent function (A9).\n\
                 \n\
                 The head is spelled exactly as a call is, and an item stands on\n\
                 a bare call too, so the two readings run together\n\
                 until the `=` decides. What carries both that far is\n\
                 `parameter_list` taking the immediate `(` the lexer reads after\n\
                 a head as well as the plain one.",
                seq(vec![
                    field("name", sym("identifier")),
                    field("parameters", sym("parameter_list")),
                    expecting("=", Stated::FunctionBody.label()),
                    nl(),
                    field("body", expr()),
                ]),
            ),
            // the open paren stands in both spellings the lexer knows.
            // A call's paren follows its head immediately, and a
            // definition's head is spelled exactly as a call is, so at
            // `f(` — where an item may be either — the
            // immediate token is the one that stands; taking it here is
            // what keeps the definition's reading alive beside the
            // call's until the `=` decides
            def(
                "parameter_list",
                "",
                seq(vec![
                    choice(vec![immediate("("), "(".into()]),
                    items(sym("parameter")),
                    ")".into(),
                ]),
            ),
            def(
                "parameter",
                "`xr: Interval`, `at: Real|None`, `Cons(d, s, _)` — a parameter\n\
                 binds a pattern and states an optional type, which stands on the\n\
                 whole slot. That `None` is the one alternative an annotation\n\
                 takes, a later analysis stage states. A positional tuple stands\n\
                 only with the fiber it reads stated after it,\n\
                 `(rho, _, pre): Primitive`.",
                choice(vec![
                    seq(vec![
                        field("name", sym("site_pattern")),
                        ":".into(),
                        field("type", sym("type_annotation")),
                    ]),
                    // the colon stands in both spellings the lexer
                    // knows, as the parameter list's paren does: a sum
                    // constructor's variant argument takes the tight
                    // colon (D:20), and at `f(x:` — where an item may
                    // be a definition's head or a bare constructor call
                    // — the immediate token is the one
                    // that stands, so taking it here keeps the
                    // parameter's reading alive until the `=` decides
                    seq(vec![
                        field("name", sym("_pattern")),
                        optional(seq(vec![
                            choice(vec![immediate(":"), ":".into()]),
                            field("type", sym("type_annotation")),
                        ])),
                    ]),
                ]),
            ),
            def(
                "type_annotation",
                "A type, or a function signature where a type stands. The\n\
                 signature stands first, since a fiber description also opens\n\
                 with a paren and takes `()`. A trailing `->` after a bare type\n\
                 is read so that the missing parentheses are named rather than\n\
                 left to the token after it; where a signature is admitted,\n\
                 source normalization states.",
                choice(vec![
                    sym("signature_type"),
                    // the bar after a type is its absence alternative
                    // wherever the annotation may take one, as the greedy
                    // reading has it: a signature's result standing in a
                    // braced kind's member keeps `| None` rather than
                    // ending the member before it
                    prec_right(
                        0,
                        seq(vec![
                            sym("fiber_type"),
                            optional(seq(vec![
                                bar(),
                                field("alternative", sym("fiber_type")),
                                refusing(bar(), Stated::AnnotationAlternative.label()),
                            ])),
                            optional(seq(vec![
                                field("arrow", "->"),
                                field("result", sym("type_annotation")),
                            ])),
                        ]),
                    ),
                ]),
            ),
            def(
                "signature_type",
                "`(Real, Real) -> Real` — the signature of a function a parameter\n\
                 receives: its argument types in parens, any number of them, and\n\
                 its result type.",
                seq(vec![
                    "(".into(),
                    items(field("argument", sym("type_annotation"))),
                    ")".into(),
                    field("arrow", "->"),
                    field("result", sym("type_annotation")),
                ]),
            ),
            def(
                "step_block",
                "`step { p <- e, … }` declares an unconditional update, and\n\
                 `step { match advance(u) { ok(v) { u <- v }, retry { :set c = 1 } } }`\n\
                 or `step { if done(u) { :exit } else { u <- advance(u) } }` an\n\
                 update whose chosen arm commits writes or runs commands.",
                seq(vec![
                    "step".into(),
                    nl(),
                    expecting(field("body", sym("step_body")), Stated::UpdateBody.label()),
                ]),
            ),
            def(
                "init_block",
                "`init { param n = 100 … cons <- initial }` — a run's\n\
                 construction: the Params a run is made from, written as\n\
                 top-level Params are, `:=` locals and the `<-` writes that give\n\
                 States their initial values. What its calculations may read,\n\
                 that a document holds one, and that it gives each State one\n\
                 initial value, a later analysis stage states.",
                seq(vec![
                    "init".into(),
                    nl(),
                    expecting(field("body", sym("init_body")), Stated::InitBody.label()),
                ]),
            ),
            def(
                "init_body",
                "An `init` block's braces: `param` declarations, `:=` locals and\n\
                 `<-` writes in source order. A `state` declared here is not part\n\
                 of the block, which source normalization states.",
                seq(vec![
                    "{".into(),
                    items(choice(vec![
                        sym("port_declaration"),
                        sym("local"),
                        sym("write"),
                    ])),
                    "}".into(),
                ]),
            ),
            def(
                "run_block",
                "`run { :zones size(cons) }` — the configuration a document\n\
                 supplies a run: session commands a fresh or restored run takes\n\
                 as its defaults. Which commands stand here and what they mean,\n\
                 a later analysis stage and the session state.",
                seq(vec![
                    "run".into(),
                    nl(),
                    expecting(field("body", sym("run_body")), Stated::RunBody.label()),
                ]),
            ),
            def(
                "run_body",
                "A `run` block's braces: commands in source order.",
                seq(vec!["{".into(), items(sym("command")), "}".into()]),
            ),
            def(
                "step_body",
                "An update block's braces: `<-` writes, which commit together, or\n\
                 `:=` locals and one step `match` or step `if`, whose chosen arm\n\
                 decides the update. Which of these a block may hold, and that it\n\
                 holds one decision at most and that last, source normalization\n\
                 states.\n\
                 \n\
                 **A step body holds no expression**, so a `match` or an `if`\n\
                 written there is always the step's own and never a value's: a\n\
                 pure `match` or `if` stands in a local's or a write's value.",
                seq(vec![
                    "{".into(),
                    items(choice(vec![
                        sym("local"),
                        sym("write"),
                        sym("step_match"),
                        sym("step_if"),
                    ])),
                    "}".into(),
                ]),
            ),
            def(
                "step_match",
                "`match advance(u, dt) { ok(v) { u <- v }, retry { :set cfl = 0.5 } }`\n\
                 — the match that decides an update. Its scrutinee and arm heads\n\
                 are a `match` expression's, and each arm's braces hold the\n\
                 actions the arm takes when selected: locals and writes, or\n\
                 locals and commands. That every variant has an arm, which arm\n\
                 commits and which recovers, and that no arm both writes and\n\
                 runs a command, a later analysis stage states.",
                seq(vec![
                    "match".into(),
                    nl(),
                    field("scrutinee", header_expr()),
                    expecting("{", Stated::MatchArms.label()),
                    items(choice(vec![
                        seq(vec![sym("step_arm"), optional(sym("step_else"))]),
                        sym("step_else"),
                    ])),
                    "}".into(),
                ]),
            ),
            def(
                "step_if",
                "`if done(u) { :exit } else if stalled(u) { :set cfl = 0.5 } else {\n\
                 u <- advance(u) }` — the conditional that decides an update. Each\n\
                 condition stands in the header's own zone, as a conditional\n\
                 expression's does, and each branch's braces hold the actions the\n\
                 branch takes when it is the first whose condition holds: the\n\
                 actions a step `match` arm takes. `else if` chains without further\n\
                 braces. **The final `else` is required**, so every update takes\n\
                 one branch and none falls through.",
                seq(vec![
                    "if".into(),
                    nl(),
                    field("condition", header_expr()),
                    expecting(field("body", sym("step_actions")), Stated::IfBody.label()),
                    expecting(cont_word("else"), Stated::StepElse.label()),
                    expecting(
                        field(
                            "alternative",
                            choice(vec![sym("step_actions"), sym("step_if")]),
                        ),
                        Stated::IfBody.label(),
                    ),
                ]),
            ),
            def(
                "step_arm",
                "`ok(v) { u <- v }` and `retry { :set cfl = 1 }` — one variant's\n\
                 arm of a step match: the head a `match` arm has, and the\n\
                 braced actions it takes when selected.",
                seq(vec![
                    field("variant", sym("identifier")),
                    optional(seq(vec![
                        "(".into(),
                        choice(vec![
                            items1(sym("named_sub_pattern")),
                            field("pattern", sym("_pattern")),
                        ]),
                        ")".into(),
                    ])),
                    expecting(field("body", sym("step_actions")), Stated::ArmBody.label()),
                ]),
            ),
            def(
                "step_else",
                "`else { :exit }` — the step arm taken where no variant's arm stood,\n\
                 as a `match`'s `else` arm is.",
                seq(vec![
                    cont_word("else"),
                    expecting(field("body", sym("step_actions")), Stated::ArmBody.label()),
                ]),
            ),
            def(
                "step_actions",
                "A step arm's or branch's braces: `:=` locals, `<-` writes and `:`\n\
                 commands in source order. **Commands stand only here**, where no\n\
                 value is read, so a `:` opening an item is a command's and never\n\
                 a configuration.",
                seq(vec![
                    "{".into(),
                    items(choice(vec![sym("arm_local"), sym("arm_write"), sym("command")])),
                    "}".into(),
                ]),
            ),
            def(
                "command",
                "`:set cfl = 0.5`, `:zones size(u)` and `:exit` — a session\n\
                 command a step arm runs when selected or a `run` block supplies:\n\
                 its name, and the parameter and value it assigns or the one value\n\
                 it is given. A name followed by `=` is a parameter; anything else\n\
                 is the value. Which commands stand where and what their arguments\n\
                 mean, a later analysis stage and the session state; the names are\n\
                 ordinary words.",
                seq(vec![
                    ":".into(),
                    field("name", sym("identifier")),
                    optional(choice(vec![
                        seq(vec![
                            field("parameter", sym("identifier")),
                            "=".into(),
                            nl(),
                            field("value", unconfigured()),
                        ]),
                        field("argument", unconfigured()),
                    ])),
                ]),
            ),
            // ---- expressions -------------------------------------------
            def(
                "function_expression",
                "`fn(x: Real) { gain * x }` — a function expression with the same
                 parameters as a named equation and a braced value body.",
                seq(vec![
                    "fn".into(),
                    nl(),
                    field("parameters", sym("parameter_list")),
                    nl(),
                    field("body", sym("body")),
                ]),
            ),
            def(
                "texture_expression",
                "`texture(|p| color)` or `texture(|p| { local := value\n color })` — a
                 deferred per-pixel body. `p` is the canvas data-coordinate
                 `Vector<Real, 2>`, and the body must return one rank-zero `Color`.
                 The binder is local to the body; this form does not make a
                 general function value",
                seq(vec![
                    "texture".into(),
                    immediate("("),
                    nl(),
                    bar(),
                    nl(),
                    field("parameter", sym("identifier")),
                    nl(),
                    bar(),
                    nl(),
                    field(
                        "body",
                        choice(vec![
                            prec_dynamic(2, sym("body")),
                            prec_dynamic(1, expr()),
                        ]),
                    ),
                    nl(),
                    ")".into(),
                ]),
            ),
            climb(
                "_expression",
                "the expression, in one table: the primary forms, then every\n\
                 operator with its precedence — tightest last",
                choice(vec![
                    sym("configurable_expression"),
                    sym("function_expression"),
                    sym("texture_expression"),
                    sym("call_expression"),
                    sym("qualified_identifier"),
                    sym("boolean"),
                    sym("none"),
                    // the tagged literal stands above the bare name, since
                    // `f` against a quote opens one and `f` alone is a name
                    sym("template_string"),
                    sym("identifier"),
                    sym("number"),
                    sym("triple_string"),
                    sym("string"),
                    sym("list"),
                    sym("product"),
                    sym("parenthesized_expression"),
                    sym("map"),
                    sym("body"),
                    sym("tap_expression"),
                    sym("for_expression"),
                    sym("each_expression"),
                    sym("fold_expression"),
                    sym("conditional_expression"),
                    sym("match_expression"),
                    sym("full_range"),
                ]),
                vec![
                    infix("binary_expression", MERGE, Assoc::Left, "left", seq(vec![field("operator", bar()), nl()]), "right")
                        .doc("`a | b` — the merge: the keyed overlay of two values, the right\noperand winning at each key. It is the loosest operator, below the\nrange, `??` and `but`, so `u | e but (x: 1.0)` is `u | (e but (x: 1.0))`\nand `a ?? b | c` is `(a ?? b) | c`. It groups left, and it is a\ncontinuation operator, so a line opening with `|` attaches to the line\nabove it. Where a type stands, the bar separates a sum's variants and\nintroduces an annotation's absence alternative instead. A value's\nparens hold a merge, `(a | b)` and `(x: a | b, y: c)`, unless arguments\nfollow the closing paren, which makes them a described constructor's\nhead, `(A | B)(B)`."),
                    prefix("unary_expression", NOT, seq(vec![field("operator", "not"), nl()]), "operand")
                        .doc("`not`, above the comparisons and below `and`"),
                    prefix("unary_expression", NEG, seq(vec![field("operator", "-"), nl()]), "operand"),
                    prefix("unary_expression", NEG, seq(vec![field("operator", "+"), nl()]), "operand")
                        .doc("unary `+`, standing wherever unary `-` does, so `+0.5` and `-0.5`\nread alike. A line opening with `+` and whitespace continues the line\nabove, the continuation token taking it as the binary operator; `+x`\nwritten against its operand at a line start is this sign."),
                    prefix("periodic_range", RANGE + 1, seq(vec![field("operator", ".."), not_ahead("{")]), "axis")
                        .operand_root("range_expression")
                        .doc("`..a..b` — a periodic axis. The bounded range after the leading\n`..` takes the expression context's precedence and exclusions. For\nexample, `..0..n + 1` wraps `0..(n + 1)` and `for i in ..0..n { i }`\nleaves the brace for the comprehension body. `a..b periodic` is\nthe equivalent postfix spelling."),
                    prefix("range_to", RANGE, seq(vec![field("operator", range_op.clone()), not_ahead("{")]), "end")
                        .doc("`..e` / `..=e` — a range with no start, an ordinary value as any\nrange is: `r = ..e`, `f(..=e)`. Its end reads at the range's own\nprecedence, so `..n - 1` is `..(n - 1)`. Where a bounded range follows\nthe `..`, the whole is the periodic axis `..a..b` instead."),
                    infix("range_expression", RANGE, Assoc::Left, "left", seq(vec![field("operator", range_op.clone()), not_ahead("{")]), "right")
                        .doc("`a..b` / `a..=b` — looser than every operator but the merge, Rust's\nown precedence, so `0..n - 1` reads `0..(n - 1)`. It groups left here,\nand a later analysis stage refuses `a..b..c`: a range states two endpoints.\nAn end reads no brace, which is a header's body after `for i in 3..`.\nThe end stands on the operator's line: `0..` is complete as the open\nrange, so a newline after the operator ends it."),
                    postfix("range_from", RANGE, "start", seq(vec![field("operator", range_op.clone()), lookahead(NO_OPERAND)]))
                        .doc("`s..` — a range with no end, where no end follows the operator\n: the range above takes one where it can. A newline after the\noperator ends it, so `r = 0..` is complete."),
                    postfix("periodic_expression", RANGE, "axis", PERIODIC)
                        .doc("`0..n periodic` — the other spelling of the periodic axis `..0..n`,\nstill accepted. It stands on a range and nowhere else, so it reads at\nthe range's own precedence and a later analysis stage refuses it on\nanything but a range: the word states an axis of a box, and a box's\naxis is a range."),
                    infix("binary_expression", OR, Assoc::Left, "left", seq(vec![field("operator", cont_word("or")), nl()]), "right"),
                    infix("binary_expression", AND, Assoc::Left, "left", seq(vec![field("operator", cont_word("and")), nl()]), "right"),
                    infix("binary_expression", COMPARE, Assoc::Left, "left", seq(vec![field("operator", compare), nl()]), "right")
                        .doc("the comparisons group left here, and a later analysis stage refuses a chain\n— `a < b < c` is two comparisons and says so"),
                    infix("binary_expression", DEFAULT, Assoc::Right, "left", seq(vec![field("operator", cont("??")), nl()]), "right")
                        .doc("`x ?? y` — the presence default: `x` where it is\npresent, `y` where it is absent. It groups right, so defaults chain,\nand stands between the comparisons and arithmetic, so `m ?? 0 > 3` is\n`(m ?? 0) > 3` and `m ?? n + 1` is `m ?? (n + 1)`. The lexer's longest\nmatch takes it over the postfix absence mark `?`."),
                    infix("binary_expression", ADD, Assoc::Left, "left", seq(vec![field("operator", cont_word("+")), nl()]), "right")
                        .doc("`+` and `-` open a line as word operators do: followed by whitespace\nthey continue the line above, so a sum may be written one term to a\nline; written against its operand, a sign begins a fresh item, so\n`[1\\n -2\\n 3]` keeps its three items"),
                    infix("binary_expression", ADD, Assoc::Left, "left", seq(vec![field("operator", cont("<>")), nl()]), "right")
                        .doc("`a <> b` — the join: the string two strings make and the list two\nlists make end to end. Keyed values combine with `|`. It stands at `+`'s\nprecedence and groups left, and it is a continuation operator, so a\nline opening with `<>` attaches to the line above it. The lexer's\nlongest match takes it over `<` followed by `>`, which is no legal\nsequence."),
                    infix("binary_expression", ADD, Assoc::Left, "left", seq(vec![field("operator", cont_word("-")), nl()]), "right"),
                    infix("binary_expression", MUL, Assoc::Left, "left", seq(vec![field("operator", choice(vec![cont("*"), cont("//"), cont("/"), cont("@")])), nl()]), "right")
                        .doc("`@` is the action operator: infix at the\nmultiplicative level, left-associative, so `g @ a @ b` is the scalar\nand `(R1 * R2) @ v` composes then acts"),
                    infix("binary_expression", POWER, Assoc::Right, "left", seq(vec![field("operator", cont("^")), nl()]), "right"),
                    infix("with_expression", ATTACH, Assoc::Left, "target", seq(vec![cont_word("with"), nl()]), "control")
                        .doc("`view with control` — attachment, chainable, never a child. The\ncontrol takes the postfix zones of its own — `with scrub(g) : cfg { … }`\n— and not a further `with`, so the chain stays flat."),
                    infix("but_expression", ATTACH, Assoc::Left, "target", seq(vec![cont_word("but"), nl()]), "override")
                        .doc("`base but override` — the product-fiber component update\n: the value on the left with the components the\noverride names replaced, at `with`'s precedence and grouping left."),
                    postfix("absent_expression", POSTFIX, "value", "?")
                        .doc("`f(x?, y)` — the argument mark: a postfix `?` says\nthe slot it stands on licenses absence. It rides the postfix chain,\nso a call result marks too — `points(vec(x, y)?)`."),
                    postfix("index_expression", POSTFIX, "target", field("index", sym("subscript"))),
                    postfix("apply_expression", POSTFIX, "head", field("arguments", sym("argument_list")))
                        .targets(&["call_expression", "parenthesized_expression", "apply_expression"])
                        .doc("`scale(2.0)(x)` and `(if c { f } else { g })(x)` — an expression that\ngives a function, applied. It stands on a call, on a parenthesized\nexpression and on another application, so applications chain left. The\nargument paren is immediate, as a named call's is, so `(f) (x)` stays two\nvalues. A description in head position is still a constructor,\n`(A | B)(B)`, and a product value is not applied."),
                    prefix(
                        "component_expression",
                        OF,
                        seq(vec![field("key", sym("component_key")), "of".into(), nl()]),
                        "value",
                    )
                    .assoc(Assoc::Right)
                    .doc("`S of u`, `0 of v`, `a of c`, `(i, j) of m` — the component read\n. It stands above every arithmetic and\ncomparison operator and above unary minus, so `0 of v + 1` adds one\nto the component and `-0 of v` negates it, and its operand is a\npostfix-level expression, so `0 of f(x)` and `0 of v[s]` read as\nwritten. It groups right, so `0 of S of u` reads the product's\ncomponent and then that value's."),
                    postfix(
                        "config_expression",
                        POSTFIX,
                        "target",
                        config_link(),
                    )
                    .targets(&["config_expression"])
                    .dynamic(1)
                    .doc("`e : map` — configuration, ascribed against a registry signature.\nIt chains, and a later key wins. A link of the chain\ntakes a dynamic precedence, so `e : a : b[i]` is two links with `b[i]`\nthe second atom rather than one link whose atom is `(a : b)[i]`."),
                    postfix(
                        "config_expression",
                        POSTFIX,
                        "target",
                        config_link(),
                    ),
                    postfix(
                        "configure_dot_expression",
                        POSTFIX,
                        "target",
                        seq(vec![field("operator", cont(".")), field("config", sym("map"))]),
                    )
                    .doc("`value.{key: expression}` — literal settings closing; links chain left"),
                    postfix("payload_expression", POSTFIX, "target", field("body", sym("body")))
                        .doc("`head(…) { items }` — call sugar for a trailing List argument; a\nbrace whose first item is a `port <-` write is the writes a control\nhead takes, which a later analysis stage decides"),
                    postfix("payload_expression", POSTFIX, "target", field("body", sym("list")))
                        .doc("`head [a, b]` — a payload of one row, exactly `head { [a, b] }`\n. The bracket opens on the head's line, as the\nbrace does, so `head` and a `[` on the next line stay two items.\nThe index takes its `[` immediately after its target, so `xs[i]`\nreads the element and `xs [i]` is this zone."),
                ],
            ),
            def(
                "call_expression",
                "a call's head is a function's name, and a used document's name is\n\
                 reached through its namespace; any other expression that gives a\n\
                 function is applied by `apply_expression`. Primes ride the head —\n\
                 `f'(x)`, the univariate derivative at the prime count's order\n\
                 — and a primed head is a call, so the parens\n\
                 follow it. **The paren follows the head immediately**, as the\n\
                 subscript's bracket follows its target: `f(x)` is a call and\n\
                 `f (x)` is the name `f` beside a parenthesized value, which is\n\
                 what lets a header's collection stand beside a bare body. A\n\
                 parenthesized fiber description heads a call too,\n\
                 `(D: Real, E: Real)(1, 0)`, which is the anonymous spelling of a\n\
                 declared product's constructor:\n\
                 in head position the parens can hold nothing else, since neither\n\
                 a product value nor a grouping takes arguments.",
                prec(
                    2,
                    choice(vec![
                        // `Shape(A: 1.0)` — a sum fiber's constructor
                        //: the head applied to a named
                        // argument stating the variant and its payload.
                        // It stands before the positional forms, since
                        // a name and a colon in the parens is what
                        // tells it from them.
                        prec_dynamic(
                            3,
                            seq(vec![
                                field("function", choice(vec![sym("qualified_identifier"), sym("identifier")])),
                                field("variants", sym("variant_arguments")),
                            ]),
                        ),
                        prec_dynamic(
                            3,
                            seq(vec![
                                field("described", sym("described_head")),
                                field("variants", sym("variant_arguments")),
                            ]),
                        ),
                        seq(vec![
                            field("function", choice(vec![sym("qualified_identifier"), sym("identifier")])),
                            field("primes", sym("primes")),
                            expecting(field("arguments", sym("argument_list")), Stated::PrimedCall.label()),
                        ]),
                        seq(vec![
                            field("function", choice(vec![sym("qualified_identifier"), sym("identifier")])),
                            field("arguments", sym("argument_list")),
                        ]),
                        // **the topology word heads its own reader**
                        //: `periodic` is reserved, so
                        // the box axis's word and a name never collide,
                        // and the reader `periodic(p)` reads the word
                        // as the head it is, the call arm taking the
                        // head's own text as it does for a name.
                        seq(vec![
                            field("function", Rule::from(PERIODIC)),
                            field("arguments", sym("argument_list")),
                        ]),
                        // **the lock's word heads its own reader**
                        //: `locked` is reserved, so the
                        // parenthetical's word and a name never collide,
                        // and the reader `locked(p)` reads the word as
                        // the head it is, the call arm taking the head's
                        // own text as it does for a name.
                        seq(vec![
                            field("function", Rule::from(LOCKED)),
                            field("arguments", sym("argument_list")),
                        ]),
                        prec_dynamic(
                            2,
                            seq(vec![
                                field("described", sym("described_head")),
                                field("arguments", sym("argument_list")),
                            ]),
                        ),
                    ]),
                ),
            ),
            def(
                "described_head",
                "`(D: Real, E: Real)` standing where a constructor's name stands —\n\
                 in `(D: Real, E: Real)(1, 0)` and in the pattern\n\
                 `(D: Real, E: Real)(D, E) := u`. The description names the\n\
                 same fiber as its alias, written where no `fiber`\n\
                 item declares one, and each component states the fiber that\n\
                 component takes. The lookahead is the\n\
                 interpreter's alone — a `component` states its own sentence for a\n\
                 missing `:`, and that sentence belongs to the declaration rather\n\
                 than to a paren the parser is still choosing between three\n\
                 readings of; tree-sitter, which is GLR, prints without it. A\n\
                 sum's variants stand here too, `(A: Real | B: Real)(A: 1.0)`\n\
                .",
                choice(descriptions(Some(described_ahead()), true, false)),
            ),
            def(
                "variant_arguments",
                "`(A: 1.0)` — the argument a sum fiber's constructor takes\n\
                : the variant it names and the payload it holds.\n\
                 The rule takes a run of them so that a call naming none or\n\
                 several is refused at elaboration, against the roster the\n\
                 declaration states, rather than by the parser.",
                seq(vec![immediate("("), items1(sym("variant_argument")), ")".into()]),
            ),
            def(
                "variant_argument",
                "`A: 1.0` — the variant a sum fiber's constructor names and the\n\
                 payload it holds. **A variant argument's colon is\n\
                 tight**: it follows the name immediately, and `name : value`\n\
                 with whitespace before the colon is a configuration zone on the\n\
                 expression `name`, read by the positional\n\
                 argument list. That is what tells the configured payload in\n\
                 `f(block : { pad: 1 } { 1 }, \"t\")` from a constructor in both\n\
                 readers (D:20).",
                seq(vec![
                    field("name", sym("identifier")),
                    immediate(":"),
                    nl(),
                    field("value", expr()),
                ]),
            ),
            def("primes", "", immediate(Rule::Pat(p::plus(Pat::Ch('\''))))),
            def(
                "argument_list",
                "the constitutive zone is positional; configuration rides after\n\
                 ':'. A slot may open with a run of `:` marks — the call-site\n\
                 derivative's slot, its colon count the order;\n\
                 the dynamic precedence keeps `f(a : style)` an ascription on `a`\n\
                 rather than `a` beside a marked second slot. The `(` is\n\
                 immediate, so a call's parens follow its head with no space\n\
                 between them.",
                seq(vec![
                    immediate("("),
                    items(choice(vec![
                        prec_dynamic(-1, seq(vec![field("mark", sym("mark")), expr()])),
                        expr(),
                    ])),
                    ")".into(),
                ]),
            ),
            def("mark", "", Rule::Pat(p::plus(Pat::Ch(':')))),
            def(
                "subscript",
                "immediate `[`: `wave[i]` indexes, and a `[` after a space or on a\n\
                 fresh line opens a row. Axis selectors are comma-separated.",
                seq(vec![
                    immediate("["),
                    nl(),
                    sym("selector"),
                    repeat(seq(vec![nl(), ",".into(), nl(), sym("selector")])),
                    nl(),
                    "]".into(),
                ]),
            ),
            def(
                "selector",
                "One axis selector: an ordinary expression — an\n\
                 Int global coordinate or a range restriction — or an open\n\
                 range, where the target's own box bounds the missing end:\n\
                 `a[4..]`, `a[..10]`, `a[..=10]`, `a[..]`.",
                choice(vec![sym("open_range"), expr()]),
            ),
            def(
                "full_range",
                "`..` — the range with neither end, an ordinary value: `r = ..`,\n\
                 `f(..)`. It stands where no end follows; `..e` takes one.",
                seq(vec![field("operator", Rule::from("..")), lookahead(NO_OPERAND)]),
            ),
            def(
                "open_range",
                "An axis open at one end or both, as a List or box entry or a\n\
                 subscript's selector, where the target's own box bounds the\n\
                 missing end. Elsewhere the same ranges are ordinary values\n\
                 through `range_to`, `range_from` and `full_range`. `..=` with no\n\
                 end has nothing to reach, which a later analysis stage says.",
                open_range(&range_op, expr, |r| prec(-1, r), RANGE),
            ),
            def(
                "header_open_range",
                "The open axis a `for` header's collection states alone,\n\
                 `for i in .. { … }`, `for i in 3.. { … }`: its ends are the\n\
                 header's own expressions, and a missing end reads no brace,\n\
                 which is the header's body.",
                // the header's expression is the climb's exclusion copy,
                // whose precedences treegram lifts to `2p + 1`: the open
                // start ties the range there, and the conflict below
                // leaves the two to the text that follows
                open_range(&range_op, header_expr, |r| prec(2 * RANGE + 1, r), 2 * RANGE + 1),
            ),
            def(
                "configurable_expression",
                "`:base :over { body }` — ordered settings atoms and a value body",
                seq(vec![
                    repeat1(config_link()),
                    nl(),
                    field("body", sym("body")),
                ]),
            ),
            def(
                "_config_atom",
                "a name, and what a name reaches: an index picks a style out of a\n\
                 list of them and a call asks a function for one.\n\
                 The chain stops before a brace, which belongs to the head, and\n\
                 the call and the index bind to the atom rather than to the\n\
                 ascription that holds it: `el : styles[i]` picks a style, where\n\
                 `(el : styles)[i]` would index a dressed element.",
                expecting(
                    choice(vec![
                        sym("map"),
                        prec_dynamic(1, sym("index_expression")),
                        prec_dynamic(1, sym("call_expression")),
                        sym("qualified_identifier"),
                        sym("identifier"),
                        sym("parenthesized_expression"),
                    ]),
                    Stated::ConfigAtom.label(),
                ),
            ),
            def(
                "fold_expression",
                "`fold u := u0 for x in seq while G : { max_iter } { body }` and\n\
                 `reduce s := s0 …` — the bounded recurrence and the header that\n\
                 answers its destination. One rule,\n\
                 because it is one header: the keyword is the whole of the\n\
                 difference. The dynamic precedence gives the brace to the body.",
                prec_dynamic(
                    1,
                    seq(vec![
                        field("keyword", choice(vec!["fold".into(), "reduce".into()])),
                        nl(),
                        field("accumulator", sym("identifier")),
                        expecting(":=", Stated::FoldSeed.label()),
                        nl(),
                        field("seed", header_expr()),
                        optional(seq(vec![
                            nl(),
                            "for".into(),
                            nl(),
                            field("element", sym("binder_list")),
                            expecting("in", Stated::FoldIn.label()),
                            nl(),
                            field("driver", choice(vec![sym("header_open_range"), header_expr()])),
                        ])),
                        optional(seq(vec![nl(), "while".into(), nl(), field("guard", header_expr())])),
                        config_chain(),
                        expecting(field("body", sym("body")), Stated::FoldBody.label()),
                    ]),
                ),
            ),
            def(
                "conditional_expression",
                "`if c { a } else { b }` — the conditional, a member of the header\n\
                 family beside `match` and `for`. The condition stands in the\n\
                 header's own zone, so the brace after it always opens the\n\
                 consequence and is never a payload on the condition. **Each branch\n\
                 is a braced body**, holding `:=` locals beside\n\
                 its one result, and its brace stands on the line the condition\n\
                 or the `else` ends. `else if` chains without further braces,\n\
                 `if a { x } else if b { y } else { z }`. Without the `else` clause\n\
                 a later analysis stage supplies `none` for the alternative.\n\
                 \n\
                 The braces make the form whole, as a `match` is: it is a primary\n\
                 expression, so `if c { a } else { b } + 1` adds one to the\n\
                 conditional, and no `else` is left for an inner `if` to take.\n\
                 `else` is a continuation word, so it may open a line of its\n\
                 own after the consequence's closing brace.",
                seq(vec![
                    "if".into(),
                    nl(),
                    field("condition", header_expr()),
                    expecting(field("consequence", sym("body")), Stated::IfBody.label()),
                    optional(seq(vec![
                        cont_word("else"),
                        expecting(
                            field(
                                "alternative",
                                choice(vec![sym("body"), sym("conditional_expression")]),
                            ),
                            Stated::IfBody.label(),
                        ),
                    ])),
                ]),
            ),
            def(
                "match_expression",
                "`match s { A(x) { x }, B(v) { norm(v) } }` — the sum fiber's\n\
                 reader, the header family's member beside `if` and `for`.\n\
                 The scrutinee stands in the header's own zone,\n\
                 so the brace after it holds the arms rather than a payload on\n\
                 the scrutinee, and the arms separate as body items do, one per\n\
                 line or by commas. A trailing `else` arm stands where no\n\
                 variant's arm did; that every variant has an arm or an `else`\n\
                 stands, elaboration states against the declared roster.",
                prec_dynamic(
                    1,
                    seq(vec![
                        "match".into(),
                        nl(),
                        field("scrutinee", header_expr()),
                        expecting(
                            "{",
                            Stated::MatchArms.label(),
                        ),
                        // an `else` arm opening a line is one token with
                        // its newline, as the conditional's `else` is, so it
                        // may follow an arm's closing brace directly
                        items(choice(vec![
                            seq(vec![sym("match_arm"), optional(sym("else_arm"))]),
                            sym("else_arm"),
                        ])),
                        "}".into(),
                    ]),
                ),
            ),
            def(
                "match_arm",
                "`A(x) { x }`, `B(X: x, Y: y) { x + y }` and `Binary { 2 }` —\n\
                 one arm of a `match`: the variant's\n\
                 name, one sub-pattern for its payload where it takes one,\n\
                 and the braced body the arm takes, an ordinary body with its\n\
                 locals and one result. Since a variant holds\n\
                 exactly one payload, the parens may hold the items of the\n\
                 payload's named-parens pattern directly, `B(X: x, Y: y)`\n\
                 standing for `B((X: x, Y: y))`; the colons tell that spelling\n\
                 from the positional one, and both are admitted. **A variant\n\
                 that takes no payload is read by its bare name**, and that an\n\
                 arm's parens agree with the roster, elaboration states.",
                seq(vec![
                    field("variant", sym("identifier")),
                    optional(seq(vec![
                        "(".into(),
                        choice(vec![
                            items1(sym("named_sub_pattern")),
                            field("pattern", sym("_pattern")),
                        ]),
                        ")".into(),
                    ])),
                    expecting(field("body", sym("body")), Stated::ArmBody.label()),
                ]),
            ),
            def(
                "else_arm",
                "`else { e }` — the arm a `match` takes where no variant's arm\n\
                 stood. One of these stands in place of the arms the\n\
                 roster is missing. Its `else` is the continuation word, so an\n\
                 `else` arm opening a line follows the arm above it whether or not\n\
                 a comma ends that arm, and on one line it may follow an arm's\n\
                 closing brace directly, as a conditional's `else` does.",
                seq(vec![
                    cont_word("else"),
                    expecting(field("body", sym("body")), Stated::ArmBody.label()),
                ]),
            ),
            comprehension(
                "for",
                "`for [i, j] in space { body }` and `for I in space body` — the\n\
                 comprehension, a member of the header family.\n\
                 The braced body has the higher dynamic precedence,\n\
                 which is how the grammar states the loop-header zone rule: a\n\
                 brace after the space is the comprehension's body, never a\n\
                 payload on the space. The brace is optional, as it is on a\n\
                 function definition — a bare body may not open with `(`, `[` or\n\
                 an operator, since juxtaposition is whitespace-insensitive here\n\
                 and the space would take them.",
            ),
            comprehension(
                "each",
                "`each x in xs { body }` and `each x in xs body` — the List\n\
                 comprehension, `for`'s sibling: it walks a\n\
                 List, a Map, a range or a box of any rank and builds a `List` of\n\
                 the body's results\n\
                 where `for` builds a located field. The header shape is `for`'s\n\
                 clause for clause.",
            ),
            def(
                "binder_list",
                "a header's binder is one pattern: a\n\
                 name takes the element whole, a bracket destructures — the site of\n\
                 a box one name per axis, or a lockstep's collections one pattern\n\
                 apiece, which a later analysis stage tells apart by the collection — and a\n\
                 constructor pattern reads components. Two or more patterns written\n\
                 with commas and no bracket are the bracket's pattern\n\
                 (`bare_list_pattern`): `for i, j in [.., ..]` is `for [i, j] in`.",
                choice(vec![sym("bare_list_pattern"), sym("_pattern")]),
            ),
            def(
                "_pattern",
                "A pattern — what stands wherever a name is bound: a\n\
                 local, a `for` binder, a parameter, a control binder and a\n\
                 top-level item. A name binds the value whole, `_` binds nothing,\n\
                 `[i, j]` reads a static list's positions,\n\
                 `Cons(d, s, tau)` reads a declared product's components in the\n\
                 declared order, `(at: p)` reads components by name\n\
                , and `{ rho, vel }` reads a Map's entries by\n\
                 key. Every sub-pattern position takes any pattern, so the form\n\
                 nests. The named parens begin the way an expression does, and\n\
                 the token after the first name decides; the braced form begins\n\
                 the way a Map literal does, and the `:=` after it decides. A\n\
                 positional tuple, `(rho, _, pre)`, stands only at a parameter or\n\
                 a local stating the fiber it reads.",
                choice(vec![
                    sym("constructor_pattern"),
                    sym("named_pattern"),
                    sym("list_pattern"),
                    sym("map_pattern"),
                    sym("identifier"),
                ]),
            ),
            def(
                "list_pattern",
                "`[i, j]`, `[[i, j], t]` — a static list destructured, one\n\
                 sub-pattern per position: the List literal read\n\
                 backwards. The length is the right side's kind's, so a list of no\n\
                 known length refuses at check time. A position is a pattern again,\n\
                 so a bracket nests in a bracket.",
                // the List literal's own separators, so the two readings
                // of a bracket share their newlines until the `:=` or the
                // `=` after it tells them apart
                seq(vec![
                    "[".into(),
                    items1(sym("_pattern")),
                    "]".into(),
                ]),
            ),
            def(
                "bare_list_pattern",
                "`i, j` and `a, [b, c]` — a static list destructured with no\n\
                 bracket, exactly `[i, j]`, wherever a whole binder stands: a\n\
                 comprehension's header, a local before its `:=` and a top-level\n\
                 pattern item before its `=`. It takes two\n\
                 positions or more, so one name stays a name. Inside a brace a\n\
                 run of names followed by `:=` is this pattern rather than an item\n\
                 and a local, `{ a, b := t … }` binding both; a position is a\n\
                 pattern again and nests with a bracket. Tree-sitter reads the\n\
                 brace's other reading, an item and then a local, beside it, and\n\
                 the dynamic precedence keeps this one, as the interpreter's\n\
                 order does.",
                prec_dynamic(
                    1,
                    seq(vec![
                        sym("_pattern"),
                        repeat1(seq(vec![
                            ",".into(),
                            nl(),
                            sym("_pattern"),
                        ])),
                    ]),
                ),
            ),
            def(
                "constructor_pattern",
                "`Cons(d, vec(sx, sy), _)` — the components of `vec` or of a\n\
                 declared product fiber, positional in the declared order, one\n\
                 sub-pattern each. It mirrors the constructor literal\n\
                , and the arity is checked against the\n\
                 declaration at elaboration. A fiber description heads it too,\n\
                 `(D: Real, E: Real)(D, E) := u`, which states the fiber the\n\
                 value takes and reads its components. The paren\n\
                 follows the head immediately, as the constructor literal's does.",
                choice(vec![
                    seq(vec![
                        field("head", sym("identifier")),
                        immediate("("),
                        items1(sym("_pattern")),
                        ")".into(),
                    ]),
                    prec_dynamic(
                        2,
                        seq(vec![
                            field("described", sym("described_head")),
                            immediate("("),
                            items1(sym("_pattern")),
                            ")".into(),
                        ]),
                    ),
                ]),
            ),
            def(
                "named_pattern",
                "`(at: p, grab: q)`, `(0: x, 2: z)` — components by key, any subset\n\
                 in any order. It mirrors the value form a readout writes for an\n\
                 unnamed product, it is the form the gesture\n\
                 products take, and an integer key reads a `vec` or a `Complex`\n\
                 by position.",
                seq(vec!["(".into(), items1(sym("named_sub_pattern")), ")".into()]),
            ),
            def(
                "named_sub_pattern",
                "",
                seq(vec![
                    field("name", choice(vec![sym("identifier"), sym("number")])),
                    ":".into(),
                    nl(),
                    field("pattern", sym("_pattern")),
                ]),
            ),
            def(
                "map_pattern",
                "`{ rho, vel }`, `{ rho: r }`, `{ pos: (x, y) }` — a Map's entries\n\
                 by key: the Map literal read backwards, with the binder\n\
                 where the literal puts the value. A bare name is the key and the\n\
                 binder at once, renaming puts a sub-pattern after the colon as a\n\
                 named-parens pattern does, and the sub-pattern nests. A key\n\
                 stands twice refuses, and each key is the subscript that reads\n\
                 it.",
                seq(vec!["{".into(), items1(sym("map_sub_pattern")), "}".into()]),
            ),
            def(
                "map_sub_pattern",
                "",
                choice(vec![
                    seq(vec![
                        field("key", sym("identifier")),
                        colon(),
                        nl(),
                        field("pattern", sym("_pattern")),
                    ]),
                    field("key", sym("identifier")),
                ]),
            ),
            def(
                "site_pattern",
                "`(rho, _, pre): Primitive` — a positional tuple, one sub-pattern\n\
                 per component of the fiber the binding site states after it, in\n\
                 declared order, a nested tuple reading a\n\
                 component's own components, `(d, (sx, _), _): Cons`. A site is a\n\
                 static list and destructures with a bracket, `[i, j]`\n\
                .",
                seq(vec![
                    "(".into(),
                    choice(vec![sym("site_pattern"), sym("_pattern")]),
                    repeat(seq(vec![
                        nl(),
                        ",".into(),
                        nl(),
                        choice(vec![sym("site_pattern"), sym("_pattern")]),
                    ])),
                    ")".into(),
                ]),
            ),
            def(
                "component_key",
                "The key of a component read: a name for a\n\
                 declared product fiber's component and for a `Color`'s channel,\n\
                 an integer for a `vec` or a `Complex`, and a\n\
                 parenthesized pair for a `Mat` or a `Metric`. Nothing else\n\
                 stands before `of`, so the key is read at elaboration rather\n\
                 than computed.",
                choice(vec![
                    sym("identifier"),
                    sym("number"),
                    seq(vec![
                        "(".into(),
                        sym("number"),
                        repeat1(seq(vec![nl(), ",".into(), nl(), sym("number")])),
                        ")".into(),
                    ]),
                ]),
            ),
            def(
                "position_pair",
                "`(0, 1)` — a `Mat`'s or a `Metric`'s entry named by its row and\n\
                 column, where a product's component key stands.",
                seq(vec![
                    "(".into(),
                    sym("number"),
                    repeat1(seq(vec![nl(), ",".into(), nl(), sym("number")])),
                    ")".into(),
                ]),
            ),
            def(
                "product",
                "`(D: 1.0, S: vec(0.3, 0.4), tau: 2.5)` — a product fiber's value\n\
                 stated component by component, and the override\n\
                 a `but` takes, one component included. A component\n\
                 key and its colon tell it from grouping parens, which hold a bare\n\
                 expression. An integer key names\n\
                 a component by position, so `v but (0: e)` updates a `vec`\n\
                .",
                seq(vec!["(".into(), items1(sym("product_component")), ")".into()]),
            ),
            def(
                "product_component",
                "the component wins over reading the key as an expression with a\n\
                 configuration after it. A parenthesized run of\n\
                 positions in key position is a component's position written out,\n\
                 `m but ((0, 1): 1.0)` one entry of a `Mat`; a key is never a site.",
                prec(
                    POSTFIX + 1,
                    seq(vec![
                        field("name", choice(vec![sym("identifier"), sym("number"), sym("position_pair")])),
                        ":".into(),
                        nl(),
                        field("value", expr()),
                    ]),
                ),
            ),
            def(
                "parenthesized_expression",
                "parens group one expression",
                // the separator runs are the product's, so the two forms
                // that open with `(` share one prefix and tree-sitter
                // defers the choice to the token that decides it
                seq(vec![
                    "(".into(),
                    repeat(sep()),
                    expr(),
                    repeat(sep()),
                    ")".into(),
                ]),
            ),
            def(
                "list",
                "a List literal, and the box literal a header walks: an entry may\n\
                 be an open range, as in `[.., 0..n]`",
                seq(vec![
                    "[".into(),
                    items(choice(vec![sym("open_range"), expr()])),
                    "]".into(),
                ]),
            ),
            def(
                "tap_expression",
                "`tap (g)? (: config)* { p <- e, … }` — the gesture-triggered writes,\n\
                 which are the whole of the control. The config zone stands between\n\
                 the head and its writes, as it does on a `fold`. The optional\n\
                 binder is the form the rest of the control roster takes\n\
                : `g` is bound to the gesture, and the body\n\
                 reads it by dot. `scrub(g)`, `hover(g)` and `wheel(g)` reach the\n\
                 same reading through `call_expression` under a juxtaposed writes\n\
                 brace, since those heads are ordinary names where `tap` is a\n\
                 keyword.",
                seq(vec![
                    "tap".into(),
                    optional(seq(vec!["(".into(), field("binder", sym("_pattern")), ")".into()])),
                    config_chain(),
                    expecting(field("body", sym("body")), Stated::TapBody.label()),
                ]),
            ),
            // ---- braces --------------------------------------------------
            def(
                "map",
                "`{ name: v, expression => w }` — a brace literal with static\n\
                 names and computed keys in source order. An empty brace is\n\
                 a literal rather than a body.",
                prec(1, seq(vec!["{".into(), items(sym("map_entry")), "}".into()])),
            ),
            def(
                "map_entry",
                "`name: v` or `expression => v` — one literal entry. A name, a colon and a value\n\
                 is also a body item configuring that name, `{ w: style }`, and\n\
                 the entry's dynamic precedence settles the brace toward the Map\n\
                . It stands on the entry rather than on the brace so\n\
                 that it grows with the entries, one configuration link being\n\
                 dynamic itself.",
                prec_dynamic(
                    2,
                    seq(vec![
                        // A brace-pattern local is a body item, not an
                        // expression key. Leave it to `local` before the
                        // speculative expression can read nested pattern
                        // fields as configuration/type annotations.
                        not_ahead(seq(vec![sym("map_pattern"), ":=".into()])),
                        // The interpreter tries a Map before a body. Recognize
                        // an annotated local before its type can be read as a
                        // value whose failure is a stated, hard diagnostic.
                        // First rule out a complete value, such as the body in
                        // `{a: {v}}`. A type like `[Int; 2]` can fail with a
                        // value-only diagnostic, so this value probe cannot
                        // commit. Require an entry boundary rather than a value
                        // prefix, so `:=` or a generic type's `>` keeps the
                        // original diagnostic path for malformed typed locals.
                        // Tree-sitter omits lookahead and keeps its GLR readings.
                        not_ahead(seq(vec![
                            sym("identifier"),
                            colon(),
                            not_ahead_soft(seq(vec![
                                expr(),
                                ahead(choice(vec![
                                    sep(), "}".into(), "=>".into(),
                                    not_ahead(Rule::Pat(p::not_class("", &[]))),
                                ])),
                            ])),
                            sym("type_annotation"),
                            ":=".into(),
                        ])),
                        choice(vec![
                            seq(vec![
                                field("key", sym("identifier")),
                                field("separator", colon()),
                                nl(),
                                field("value", expr()),
                                // A configuration expression may itself be a
                                // computed key: `key: settings => value`.
                                not_ahead(cont("=>")),
                            ]),
                            seq(vec![
                                field("key", expr()),
                                field("separator", cont("=>")),
                                nl(),
                                field("value", expr()),
                            ]),
                        ]),
                    ]),
                ),
            ),
            def(
                "body",
                "A braced body can hold `:=` locals, expressions and `<-`\n\
                 writes. The enclosing construct determines which items it accepts.",
                seq(vec![
                    "{".into(),
                    items(choice(vec![
                        sym("local"),
                        sym("state_local"),
                        sym("write"),
                        expr(),
                    ])),
                    "}".into(),
                ]),
            ),
            def(
                "local",
                "`x := e` and `Cons(d, s, _) := u` — a local, whose left side is a\n\
                 pattern. The parenthesized patterns begin the way an\n\
                 expression does, and the `:=` is what tells a local from a bare\n\
                 item. A local states an optional fiber after `:`, `a: Real := 3`,\n\
                 and the value it binds is held to it; the\n\
                 lowering states that the annotation stands on a bare name, since\n\
                 a pattern already states what the value is. The annotation's\n\
                 colon is the one a Map entry and a configuration zone take, so\n\
                 a brace opening `{ c: Real := 2` shifts one token for all\n\
                 three readings and keeps them alive to the `:=` that settles\n\
                 them. A positional tuple stands only with the fiber it reads\n\
                 stated after it, `(rho, _, pre): Primitive := p`\n\
                .",
                local(expr()),
            ),
            def(
                "state_local",
                "`state name := init` — a local transient port, declared inside a\n\
                 block or a function body. It states an\n\
                 optional fiber after `:` as every other binding site does\n\
                .",
                seq(vec![
                    "state".into(),
                    field("name", sym("identifier")),
                    optional(seq(vec![":".into(), field("type", sym("type_annotation"))])),
                    expecting(":=", Stated::StateLocal.label()),
                    nl(),
                    field("value", expr()),
                ]),
            ),
            def(
                "write",
                "`p <- e` — this port takes that expression's value, one batch.\n\
                 A write names a whole State.",
                write(expr()),
            ),
            def(
                "arm_local",
                "A local in a step arm, as any local, its value read without a\n\
                 configuration zone of its own so that a command opening the next\n\
                 line is the next action.",
                local(unconfigured()),
            ),
            def(
                "arm_write",
                "A write in a step arm, as any write, its value read without a\n\
                 configuration zone of its own so that a command opening the next\n\
                 line is the next action.",
                write(unconfigured()),
            ),
            // ---- tokens --------------------------------------------------
            def(
                "qualified_identifier",
                "`fig::panel` — one qualified identifier reaching into a\n\
                 namespace: a used document's, or one the language\n\
                 knows. `::` is the namespace separator everywhere, and it is the\n\
                 only one; a component is read by its key with `of`. The\n\
                 lowering joins the segments into one name and elaboration reads\n\
                 it by what the head names.",
                seq(vec![
                    field("namespace", sym("identifier")),
                    repeat1(seq(vec!["::".into(), field("name", sym("identifier"))])),
                ]),
            ),
            def(
                "template_string",
                "`f\"e = {e:.3} deg\"` and `f\"\"\"…\"\"\"` — the tagged literal, whose\n\
                 holes hold expressions. The `f` stands against the\n\
                 opening quote and tags it, so an untagged literal keeps every\n\
                 meaning it has, braces included. A chunk is the text between the\n\
                 holes; `{{` and `}}` spell a brace; an escape is read as the\n\
                 quoted literal's is, and the triple-quoted form takes its holes\n\
                 with the raw form's other rules. A hole holds any expression of\n\
                 the language, resolved in the enclosing scope as any\n\
                 subexpression is, and states an optional format after `:`.\n\
                 \n\
                 The literal desugars to the join before any node exists, so the\n\
                 graph holds what the operator spelling holds.",
                choice(vec![
                    seq(vec![
                        alias(token(Rule::Pat(p::text("f\"\"\""))), "f\"\"\""),
                        repeat(choice(vec![
                            sym("raw_chunk"),
                            sym("raw_quote"),
                            sym("brace_escape"),
                            sym("substitution"),
                        ])),
                        immediate("\"\"\""),
                    ]),
                    seq(vec![
                        alias(token(Rule::Pat(p::text("f\""))), "f\""),
                        repeat(choice(vec![sym("chunk"), sym("escape"), sym("substitution")])),
                        immediate("\""),
                    ]),
                ]),
            ),
            def(
                "chunk",
                "the text between a quoted tagged literal's holes: everything but\n\
                 the delimiter, the braces a hole and its escape are spelled\n\
                 with, a backslash and a newline",
                immediate(Rule::Pat(p::plus(p::not_class("\"{}\\\n", &[])))),
            ),
            def(
                "raw_chunk",
                "the same, inside `f\"\"\"…\"\"\"`: a backslash and a newline stand\n\
                 for themselves, as in the untagged raw literal, and so does a\n\
                 quotation mark where three do not close the literal; the text\n\
                 reaches the value as written",
                immediate(Rule::Pat(p::plus(p::alt(vec![
                    p::not_class("\"{}", &[]),
                    p::seq(vec![Pat::Ch('"'), p::not_class("\"{}", &[])]),
                    p::seq(vec![Pat::Ch('"'), Pat::Ch('"'), p::not_class("\"{}", &[])]),
                ])))),
            ),
            def(
                "raw_quote",
                "`\"` or `\"\"` inside `f\"\"\"…\"\"\"` where a brace follows — raw text\n\
                 that a raw chunk, whose quotes take a following character, cannot\n\
                 end with. Three quotation marks close the literal instead.",
                seq(vec![
                    not_ahead(immediate("\"\"\"")),
                    immediate(Rule::Pat(p::alt(vec![p::text("\"\""), p::text("\"")]))),
                ]),
            ),
            def(
                "brace_escape",
                "`{{` and `}}` inside `f\"\"\"…\"\"\"` — a brace written as two, since a\n\
                 single brace opens a hole; the raw form has no backslash escape.",
                immediate(Rule::Pat(p::alt(vec![p::text("{{"), p::text("}}")]))),
            ),
            def(
                "escape",
                "`\\n`, `\\\"`, `{{` and `}}` — one character written as two inside\n\
                 `f\"…\"`. The backslash escapes are the quoted literal's\n\
                 and the doubled braces are the tagged literal's own,\n\
                 since a single brace opens a hole.",
                immediate(Rule::Pat(p::alt(vec![
                    p::seq(vec![Pat::Ch('\\'), Pat::Any]),
                    p::text("{{"),
                    p::text("}}"),
                ]))),
            ),
            def(
                "substitution",
                "`{e}` and `{e:.3}` — one hole of a tagged literal: an expression,\n\
                 and the format its value is written in. The configuration zone\n\
                 is left out of the hole's expression, since the colon inside a\n\
                 hole opens the format: a configured value is bound above the\n\
                 literal and named here.",
                seq(vec![
                    immediate("{"),
                    nl(),
                    expecting(
                        field("expr", unconfigured()),
                        Stated::TemplateHole.label(),
                    ),
                    optional(field("spec", sym("format_spec"))),
                    nl(),
                    expecting("}", Stated::TemplateClose.label()),
                ]),
            ),
            def(
                "format_spec",
                "`:.3`, `:sci`, `:eng` and `:.3sci` — the format a hole's value is\n\
                 written in: `fmt`'s two keys and nothing more, the digits after\n\
                 the point and the notation. It stands immediately after the\n\
                 expression, with no space before the colon, which is what tells\n\
                 it from the configuration zone's colon. Which texts are formats,\n\
                 a later analysis stage states, so a spelling that is none is named in a\n\
                 sentence rather than left to the closing brace.",
                immediate(Rule::Pat(p::seq(vec![
                    Pat::Ch(':'),
                    p::plus(p::class("._", &[('A', 'Z'), ('a', 'z'), ('0', '9')])),
                ]))),
            ),
            def("identifier", "", Rule::Pat(word)),
            def(
                "number",
                "the fractional part takes at least one digit, so the dots of\n\
                 `0..10` belong to the range and not to the number; `1.0` is the\n\
                 spelling of one as a Real, and `1.` is not a literal",
                number,
            ),
            def("string", "", string),
            def(
                "triple_string",
                "`\"\"\"…\"\"\"` — the multi-line literal. Three quotes win\n\
                 over two by the lexer's longest match, so `\"\"` keeps its meaning.\n\
                 The contents are raw, and the content token states exactly the\n\
                 scan: everything up to the first `\"\"\"`. Its own node carries the\n\
                 prose, which is what `injections.scm` renders as markdown.",
                seq(vec![
                    "\"\"\"".into(),
                    optional(field("text", sym("triple_string_content"))),
                    immediate("\"\"\""),
                ]),
            ),
            def("triple_string_content", "", immediate(Rule::Pat(triple_content))),
            def("boolean", "", choice(vec!["true".into(), "false".into()])),
            def(
                "none",
                "`none` — the None unit kind's sole value: the\n\
                 literal a hover writes at the pointer's leaving, and the one a\n\
                 durable absent port carries in its text.",
                "none".into(),
            ),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The keywords the grammar extracts are the lexer's table, word
    /// for word.
    #[test]
    fn the_grammar_states_the_lexers_keywords() {
        let mut from_lexer: Vec<String> = crate::lexer::KEYWORDS
            .iter()
            .map(|w| w.to_string())
            .collect();
        from_lexer.sort();
        assert_eq!(grammar().keywords(), from_lexer);
    }
}
