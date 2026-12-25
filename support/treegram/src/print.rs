//! The grammar as a `grammar.js`, the text `tree-sitter generate`
//! reads, and as the `grammar.json` that text evaluates to, which the
//! generator also reads directly. Every combinator prints as its
//! tree-sitter spelling, a [`Climb`] prints as one `prec`-annotated
//! rule per operator node beside the expression rule's `choice`, and
//! the interpreter's own constructs print as the rule they wrap or as
//! nothing. Both forms come from one presentation of the grammar,
//! so they state the same rules.
//!
//! Where the grammar names a newline token or states lookaheads, the
//! presentation reads them through an external scanner, which
//! [`crate::scanner()`] prints from the same value: the newline token,
//! every lookahead and each operator that may open a line and is a prefix
//! operator too are `externals`, a newline is otherwise an extra, and the
//! newlines a rule allows with `repeat` of the token print as nothing.

use crate::json::Json;
use crate::rule::{Assoc, Body, Climb, Def, Form, Grammar, Op, Rule};

/// The `grammar.js` text of a grammar.
pub fn print(g: &Grammar) -> String {
    let p = Presentation::of(g);
    let mut out = String::new();
    if !g.doc.is_empty() {
        out.push_str("/**\n");
        for line in g.doc.lines() {
            if line.is_empty() {
                out.push_str(" *\n");
            } else {
                out.push_str(" * ");
                out.push_str(line);
                out.push('\n');
            }
        }
        out.push_str(" */\n\n");
    }
    out.push_str("module.exports = grammar({\n");
    out.push_str(&format!("  name: {},\n\n", js_string(&g.name)));
    out.push_str("  extras: ($) => ");
    out.push_str(&render(&Js::list(p.extras.clone()), 2, 80));
    out.push_str(",\n\n");
    if !p.externals.is_empty() {
        let names: Vec<Js> = p.externals.iter().map(External::js).collect();
        out.push_str("  externals: ($) => ");
        out.push_str(&render(&Js::list(names), 2, 80));
        out.push_str(",\n\n");
    }
    if let Some(w) = &g.word {
        out.push_str(&format!("  word: ($) => $.{w},\n\n"));
    }
    if !g.conflicts.is_empty() {
        out.push_str("  conflicts: ($) => [\n");
        for c in &g.conflicts {
            let names: Vec<String> = c.iter().map(|n| format!("$.{n}")).collect();
            out.push_str(&format!("    [{}],\n", names.join(", ")));
        }
        out.push_str("  ],\n\n");
    }
    out.push_str("  rules: {\n");
    for (i, (name, doc, rule)) in p.rules.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        for line in doc.lines() {
            out.push_str("    //");
            if !line.is_empty() {
                out.push(' ');
                out.push_str(line);
            }
            out.push('\n');
        }
        let arg = if mentions_symbol(rule) { "($)" } else { "(_)" };
        let flat = format!("    {name}: {arg} => {},", render(rule, 4, usize::MAX));
        if flat.len() <= 80 {
            out.push_str(&flat);
            out.push('\n');
        } else {
            out.push_str(&format!("    {name}: {arg} =>\n      "));
            out.push_str(&render(rule, 6, 80));
            out.push_str(",\n");
        }
    }
    out.push_str("  },\n});\n");
    out
}

/// The `grammar.json` text of a grammar: what the `grammar.js`
/// [`print()`] writes evaluates to under tree-sitter's DSL, and what
/// `tree-sitter generate` reads without running JavaScript.
pub fn print_json(g: &Grammar) -> String {
    let p = Presentation::of(g);
    let names = |list: &[String]| Json::Arr(list.iter().map(|n| Json::str(n)).collect());
    let externals = |list: &[External]| Json::Arr(list.iter().map(|e| e.js().to_json()).collect());
    let mut fields = vec![
        (
            "$schema",
            Json::str(
                "https://tree-sitter.github.io/tree-sitter/assets/schemas/grammar.schema.json",
            ),
        ),
        ("name", Json::str(&g.name)),
    ];
    if let Some(w) = &g.word {
        fields.push(("word", Json::str(w)));
    }
    fields.extend([
        (
            "rules",
            Json::Obj(
                p.rules
                    .iter()
                    .map(|(name, _, rule)| (name.clone(), rule.to_json()))
                    .collect(),
            ),
        ),
        (
            "extras",
            Json::Arr(p.extras.iter().map(Js::to_json).collect()),
        ),
        (
            "conflicts",
            Json::Arr(g.conflicts.iter().map(|c| names(c)).collect()),
        ),
        ("precedences", Json::Arr(Vec::new())),
        ("externals", externals(&p.externals)),
        ("inline", Json::Arr(Vec::new())),
        ("supertypes", Json::Arr(Vec::new())),
        ("reserved", Json::Obj(Vec::new())),
    ]);
    let doc = Json::Obj(
        fields
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    );
    let mut out = doc.pretty();
    out.push('\n');
    out
}

/// The external token the scanner returns in tree-sitter's error
/// recovery, where every external token is valid at once: it stands in
/// no rule, and the scanner returns nothing while it is valid.
pub(crate) const ERROR_SENTINEL: &str = "_error_sentinel";

/// An external token: one the grammar names, or an operator that may open
/// a line, which tree-sitter's own lexer reads but which is listed so the
/// scanner learns whether the parser can take it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum External {
    Named(String),
    /// The operator's text, and the pattern of the token it is printed as,
    /// or none where it is printed as its text.
    Continuation {
        text: String,
        token: Option<String>,
    },
}

impl External {
    fn js(&self) -> Js {
        match self {
            External::Named(name) => Js::sym(name),
            External::Continuation { text, token: None } => Js::str(text),
            External::Continuation {
                token: Some(pattern),
                ..
            } => Js::call("token", vec![Js::Pat(pattern.clone())]),
        }
    }
}

/// The external tokens of a grammar, in the order the scanner numbers
/// them: the newline token, each lookahead, each operator that may open a
/// line, and the error sentinel. None where the grammar states neither a
/// newline token nor a lookahead.
pub(crate) fn externals(g: &Grammar) -> Vec<External> {
    let mut out: Vec<External> = g.newline.iter().cloned().map(External::Named).collect();
    out.extend(g.lookaheads.iter().map(|l| External::Named(l.name.clone())));
    if !out.is_empty() {
        if g.newline.is_some() {
            out.extend(crate::scanner::continuations(g));
        }
        out.push(External::Named(ERROR_SENTINEL.to_string()));
    }
    out
}

/// What tree-sitter reads of a grammar: its extras, its external
/// tokens, and every rule in order — name, the prose above it in
/// `grammar.js`, and its body.
struct Presentation<'g> {
    g: &'g Grammar,
    extras: Vec<Js>,
    externals: Vec<External>,
    rules: Vec<(String, String, Js)>,
}

impl<'g> Presentation<'g> {
    fn of(g: &'g Grammar) -> Presentation<'g> {
        let mut p = Presentation {
            g,
            extras: Vec::new(),
            externals: externals(g),
            rules: Vec::new(),
        };
        p.extras = g.extras.iter().filter_map(|r| p.js(r)).collect();
        if let Some(newline) = &g.newline {
            // the newline the scanner does not take is whitespace
            let def = g
                .def(newline)
                .unwrap_or_else(|| panic!("the newline token `{newline}` is no rule"));
            let Body::Rule(r) = &def.body else {
                panic!("the newline token `{newline}` is an expression rule");
            };
            p.extras.extend(p.js(r));
        }
        p.rules = g
            .rules
            .iter()
            .filter(|d| g.newline.as_ref() != Some(&d.name))
            .flat_map(|d| p.printed_rules(d))
            .collect();
        p
    }

    /// The rules a definition prints as: one for an ordinary rule, and
    /// for a climb the expression rule followed by one rule per
    /// operator node.
    fn printed_rules(&self, d: &Def) -> Vec<(String, String, Js)> {
        match &d.body {
            Body::Rule(r) => vec![(
                d.name.clone(),
                d.doc.clone(),
                self.js(r).unwrap_or_else(blank),
            )],
            Body::Climb(c) => self.climb_rules(&d.name, &d.doc, c),
        }
    }

    fn climb_rules(&self, name: &str, doc: &str, c: &Climb) -> Vec<(String, String, Js)> {
        let mut alts: Vec<Js> = match &c.primary {
            Rule::Choice(rs) => rs.iter().filter_map(|r| self.js(r)).collect(),
            r => self.js(r).into_iter().collect(),
        };
        let mut nodes: Vec<&str> = Vec::new();
        for op in &c.ops {
            // an operator whose text is the interpreter's alone — a
            // refusal — has nothing for tree-sitter to read
            if self.seq_items(op_text(op)).is_empty() {
                continue;
            }
            if !nodes.contains(&op.node.as_str()) {
                nodes.push(&op.node);
                alts.push(Js::sym(&op.node));
            }
        }
        let mut out = vec![(name.to_string(), doc.to_string(), Js::call("choice", alts))];
        for node in nodes {
            let ops: Vec<_> = c.ops.iter().filter(|o| o.node == node).collect();
            let docs: Vec<&str> = ops
                .iter()
                .map(|o| o.doc.as_str())
                .filter(|d| !d.is_empty())
                .collect();
            let mut forms: Vec<Js> = Vec::new();
            for op in &ops {
                if self.seq_items(op_text(op)).is_empty() {
                    continue;
                }
                let expr = Js::sym(name);
                let body = match &op.form {
                    Form::Prefix {
                        head,
                        operand,
                        root,
                    } => {
                        let mut items = self.seq_items(head);
                        let operand_rule = match root {
                            Some(node) => Js::sym(node),
                            None => expr,
                        };
                        items.push(Js::call("field", vec![Js::str(operand), operand_rule]));
                        Js::call("seq", items)
                    }
                    Form::Infix { left, op: o, right } => {
                        let mut items = vec![Js::call("field", vec![Js::str(left), expr.clone()])];
                        items.extend(self.seq_items(o));
                        items.push(Js::call("field", vec![Js::str(right), expr]));
                        Js::call("seq", items)
                    }
                    Form::Postfix {
                        target,
                        tail,
                        targets,
                    } => {
                        let t = match targets {
                            Some(ks) => Js::call("choice", ks.iter().map(|k| Js::sym(k)).collect()),
                            None => expr,
                        };
                        let mut items = vec![Js::call("field", vec![Js::str(target), t])];
                        items.extend(self.seq_items(tail));
                        Js::call("seq", items)
                    }
                };
                // the interpreter reads a prefix operator's operand at the
                // operator's own precedence, so an operator of that
                // precedence after the operand extends the operand rather
                // than the prefix form: tree-sitter's right associativity,
                // whatever the operator states
                let prec = match (&op.form, op.assoc) {
                    (Form::Prefix { .. }, _) | (_, Assoc::Right) => "prec.right",
                    (_, Assoc::None) => "prec",
                    (_, Assoc::Left) => "prec.left",
                };
                forms.push(Js::call(prec, vec![Js::num(op.prec), body]));
            }
            if forms.is_empty() {
                continue;
            }
            let rule = if forms.len() == 1 {
                forms.pop().unwrap()
            } else {
                Js::call("choice", forms)
            };
            out.push((node.to_string(), docs.join("\n"), rule));
        }
        out
    }

    /// A rule's items as the members of a `seq`, flattened one level.
    fn seq_items(&self, r: &Rule) -> Vec<Js> {
        match r {
            Rule::Seq(rs) => rs.iter().filter_map(|r| self.js(r)).collect(),
            r => self.js(r).into_iter().collect(),
        }
    }

    /// Whether a rule is `repeat` of the newline token the scanner reads,
    /// which prints as nothing: a newline the parser cannot take as a
    /// separator is whitespace.
    fn optional_newlines(&self, r: &Rule) -> bool {
        matches!((r, &self.g.newline), (Rule::Repeat(inner), Some(n)) if **inner == Rule::Sym(n.clone()))
    }

    /// A rule as JavaScript, or nothing where the rule is the
    /// interpreter's alone.
    fn js(&self, r: &Rule) -> Option<Js> {
        if self.optional_newlines(r) {
            return None;
        }
        Some(match r {
            Rule::Blank => blank(),
            Rule::Str(s) => Js::str(s),
            Rule::Pat(p) => Js::Pat(p.to_regex()),
            Rule::Sym(n) => Js::sym(n),
            Rule::Lookahead(n) => Js::sym(n),
            // a sequence inside a sequence, and a choice inside a choice,
            // print flat: the nesting says nothing tree-sitter reads
            Rule::Seq(rs) => {
                let mut items: Vec<Js> = Vec::new();
                for r in rs {
                    match r {
                        Rule::Seq(inner) => items.extend(inner.iter().filter_map(|r| self.js(r))),
                        r => items.extend(self.js(r)),
                    }
                }
                match items.len() {
                    0 => blank(),
                    1 => items.into_iter().next().unwrap(),
                    _ => Js::call("seq", items),
                }
            }
            Rule::Choice(rs) => {
                let mut items: Vec<Js> = Vec::new();
                for r in rs {
                    match r {
                        Rule::Choice(inner) => {
                            items.extend(inner.iter().filter_map(|r| self.js(r)))
                        }
                        r => items.extend(self.js(r)),
                    }
                }
                // a choice whose alternatives are all the interpreter's — a
                // lookahead check — prints as nothing, since an empty
                // `choice()` would match nothing at all
                match items.len() {
                    0 => return None,
                    1 => items.into_iter().next().unwrap(),
                    _ => Js::call("choice", items),
                }
            }
            Rule::Repeat(r) => Js::call("repeat", vec![self.js(r)?]),
            Rule::Repeat1(r) => Js::call("repeat1", vec![self.js(r)?]),
            Rule::Optional(r) => Js::call("optional", vec![self.js(r)?]),
            Rule::Prec(n, r) => Js::call("prec", vec![Js::num(*n), self.js(r)?]),
            Rule::PrecLeft(n, r) => Js::call("prec.left", vec![Js::num(*n), self.js(r)?]),
            Rule::PrecRight(n, r) => Js::call("prec.right", vec![Js::num(*n), self.js(r)?]),
            Rule::PrecDynamic(n, r) => Js::call("prec.dynamic", vec![Js::num(*n), self.js(r)?]),
            Rule::Token(r) => match (&**r, &self.g.newline) {
                // a token carrying its leading newlines: the scanner
                // tells the line it opens from a fresh one and leaves the
                // newlines to the extras, so the token is its text alone,
                // and one that must open a line is the text it aliases
                (Rule::Pat(p), Some(_)) => match crate::scanner::without_lead(p) {
                    Some(Some(rest)) => rest.js(),
                    Some(None) => return None,
                    None => Js::call("token", vec![self.js(r)?]),
                },
                _ => Js::call("token", vec![self.js(r)?]),
            },
            Rule::Immediate(r) => Js::call("token.immediate", vec![self.js(r)?]),
            Rule::Field(f, r) => Js::call("field", vec![Js::str(f), self.js(r)?]),
            Rule::Alias(r, name) => match self.js(r)? {
                Js::Str(text) if text == *name => Js::Str(text),
                rule => Js::call("alias", vec![rule, Js::str(name)]),
            },
            Rule::NotAhead(_) | Rule::NotAheadSoft(_) | Rule::Ahead(_) | Rule::Refuse(..) => {
                return None
            }
            Rule::Expect(r, _) | Rule::Recover(r, _) => self.js(r)?,
        })
    }
}

/// The text an operator matches beside its operands.
pub(crate) fn op_text(op: &Op) -> &Rule {
    match &op.form {
        Form::Prefix { head, .. } => head,
        Form::Infix { op, .. } => op,
        Form::Postfix { tail, .. } => tail,
    }
}

fn blank() -> Js {
    Js::call("blank", vec![])
}

fn mentions_symbol(j: &Js) -> bool {
    match j {
        Js::Sym(_) => true,
        Js::Str(_) | Js::Num(_) | Js::Pat(_) => false,
        Js::Call(_, args) | Js::List(args) => args.iter().any(mentions_symbol),
    }
}

/// A tree-sitter DSL expression: laid out as JavaScript by [`render`],
/// and as the `grammar.json` rule it evaluates to by [`Js::to_json`].
#[derive(Clone, Debug)]
enum Js {
    /// `$.name`.
    Sym(String),
    /// A string literal.
    Str(String),
    Num(i32),
    /// A regex, without its delimiters.
    Pat(String),
    /// A DSL function applied to its arguments: `seq`, `prec.left`, ….
    Call(String, Vec<Js>),
    List(Vec<Js>),
}

impl Js {
    fn call(name: &str, args: Vec<Js>) -> Js {
        Js::Call(name.to_string(), args)
    }
    fn list(items: Vec<Js>) -> Js {
        Js::List(items)
    }
    fn sym(name: &str) -> Js {
        Js::Sym(name.to_string())
    }
    fn str(s: &str) -> Js {
        Js::Str(s.to_string())
    }
    fn num(n: i32) -> Js {
        Js::Num(n)
    }

    /// The `grammar.json` rule tree-sitter's DSL evaluates this
    /// expression to.
    fn to_json(&self) -> Json {
        let rule = |kind: &str, fields: Vec<(&str, Json)>| {
            let mut all = vec![("type".to_string(), Json::str(kind))];
            all.extend(fields.into_iter().map(|(k, v)| (k.to_string(), v)));
            Json::Obj(all)
        };
        let members = |args: &[Js]| Json::Arr(args.iter().map(Js::to_json).collect());
        match self {
            Js::Sym(name) => rule("SYMBOL", vec![("name", Json::str(name))]),
            Js::Str(s) => rule("STRING", vec![("value", Json::str(s))]),
            Js::Pat(p) => rule("PATTERN", vec![("value", Json::str(p))]),
            Js::Num(n) => Json::Num(*n),
            Js::List(items) => members(items),
            Js::Call(f, args) => match (f.as_str(), args.as_slice()) {
                ("blank", []) => rule("BLANK", vec![]),
                ("seq", args) => rule("SEQ", vec![("members", members(args))]),
                ("choice", args) => rule("CHOICE", vec![("members", members(args))]),
                ("optional", [r]) => rule(
                    "CHOICE",
                    vec![(
                        "members",
                        Json::Arr(vec![r.to_json(), rule("BLANK", vec![])]),
                    )],
                ),
                ("repeat", [r]) => rule("REPEAT", vec![("content", r.to_json())]),
                ("repeat1", [r]) => rule("REPEAT1", vec![("content", r.to_json())]),
                ("token", [r]) => rule("TOKEN", vec![("content", r.to_json())]),
                ("token.immediate", [r]) => rule("IMMEDIATE_TOKEN", vec![("content", r.to_json())]),
                ("field", [Js::Str(name), r]) => rule(
                    "FIELD",
                    vec![("name", Json::str(name)), ("content", r.to_json())],
                ),
                ("alias", [r, Js::Str(value)]) => rule(
                    "ALIAS",
                    vec![
                        ("content", r.to_json()),
                        ("named", Json::Bool(false)),
                        ("value", Json::str(value)),
                    ],
                ),
                (prec, [n, r]) if prec.starts_with("prec") => {
                    let kind = match prec {
                        "prec" => "PREC",
                        "prec.left" => "PREC_LEFT",
                        "prec.right" => "PREC_RIGHT",
                        "prec.dynamic" => "PREC_DYNAMIC",
                        other => panic!("no precedence `{other}`"),
                    };
                    rule(kind, vec![("value", n.to_json()), ("content", r.to_json())])
                }
                (f, args) => panic!("no DSL function `{f}` of {} arguments", args.len()),
            },
        }
    }
}

fn js_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The expression at `indent`, on one line where it fits in `width`
/// columns and one argument per line otherwise.
fn render(j: &Js, indent: usize, width: usize) -> String {
    let flat = flat(j);
    if indent + flat.len() <= width {
        return flat;
    }
    let (open, close, args) = match j {
        Js::Call(name, args) => (format!("{name}("), ")", args),
        Js::List(items) => ("[".to_string(), "]", items),
        _ => return flat,
    };
    let pad = " ".repeat(indent + 2);
    let mut out = open;
    out.push('\n');
    for a in args {
        out.push_str(&pad);
        out.push_str(&render(a, indent + 2, width));
        out.push_str(",\n");
    }
    out.push_str(&" ".repeat(indent));
    out.push_str(close);
    out
}

fn flat(j: &Js) -> String {
    match j {
        Js::Sym(name) => format!("$.{name}"),
        Js::Str(s) => js_string(s),
        Js::Num(n) => n.to_string(),
        Js::Pat(p) => format!("/{p}/"),
        Js::Call(name, args) => {
            let items: Vec<String> = args.iter().map(flat).collect();
            format!("{name}({})", items.join(", "))
        }
        Js::List(items) => {
            let items: Vec<String> = items.iter().map(flat).collect();
            format!("[{}]", items.join(", "))
        }
    }
}
