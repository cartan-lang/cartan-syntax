//! The grammar's node roster, as tree-sitter would state it.
//!
//! An editor's `.scm` file is a consumer of the grammar's node roster:
//! it names node types, fields and child positions, and an editor
//! refuses to load a language whose query names one the compiled
//! grammar does not produce. The grammar is a [`Grammar`] here, so the
//! roster is computable — [`Grammar::roster`] states every visible node
//! type, the fields each node states and the node types each field and
//! child position holds.
//!
//! A pattern token produces no queryable anonymous node type, and
//! neither does a `token(…)` whose body is more than one literal. Such a
//! token reaches a query through the named rule that holds it.

use std::collections::{BTreeMap, BTreeSet};

use crate::rule::{is_hidden, Body, Form, Grammar, Rule};

/// What one visible named node holds: the fields it states with the
/// node types each takes, and the node types standing under it outside
/// any field. Both sets hold anonymous node types beside named ones,
/// spelled as the token's own text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NodeType {
    pub fields: BTreeMap<String, BTreeSet<String>>,
    pub children: BTreeSet<String>,
}

/// The grammar's node roster: what `tree-sitter generate` writes as
/// `node-types.json`, computed from the grammar value.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Roster {
    /// Every visible named node type: a rule whose name is not hidden,
    /// and the node each operator of a [`crate::rule::Climb`] builds.
    pub named: BTreeSet<String>,
    /// Every anonymous node type: a literal a rule states outside a
    /// multi-part `token(…)`, and every `alias(…, "name")` name.
    pub anonymous: BTreeSet<String>,
    /// One entry per named node type.
    pub nodes: BTreeMap<String, NodeType>,
    /// Every field name the grammar states anywhere.
    pub fields: BTreeSet<String>,
    /// The named extras, which stand under every node.
    pub extras: BTreeSet<String>,
}

// ---- the roster ---------------------------------------------------------

impl Grammar {
    /// The grammar's node roster, walked off the rules the way
    /// [`crate::print()`] walks them to write `grammar.js`. The module
    /// doc states the tokens it leaves out.
    pub fn roster(&self) -> Roster {
        let mut r = Roster::default();
        for d in &self.rules {
            if !is_hidden(&d.name) {
                r.named.insert(d.name.clone());
            }
            if let Body::Climb(c) = &d.body {
                for op in &c.ops {
                    if op_prints(op.form.text()) {
                        r.named.insert(op.node.clone());
                    }
                }
            }
        }
        for d in &self.rules {
            if !is_hidden(&d.name) {
                let mut n = NodeType::default();
                self.walk_def(&d.name, &mut n, &mut Vec::new());
                r.nodes.insert(d.name.clone(), n);
            }
            let Body::Climb(c) = &d.body else { continue };
            let whole = self.produces(&Rule::Sym(d.name.clone()));
            for op in &c.ops {
                if !op_prints(op.form.text()) {
                    continue;
                }
                let n = r.nodes.entry(op.node.clone()).or_default();
                match &op.form {
                    Form::Prefix {
                        head,
                        operand,
                        root,
                    } => {
                        self.walk(head, n, &mut Vec::new());
                        let kinds = n.fields.entry(operand.clone()).or_default();
                        match root {
                            Some(kind) => {
                                kinds.insert(kind.clone());
                            }
                            None => kinds.extend(whole.iter().cloned()),
                        }
                    }
                    Form::Infix {
                        left,
                        op: text,
                        right,
                    } => {
                        n.fields
                            .entry(left.clone())
                            .or_default()
                            .extend(whole.iter().cloned());
                        self.walk(text, n, &mut Vec::new());
                        n.fields
                            .entry(right.clone())
                            .or_default()
                            .extend(whole.iter().cloned());
                    }
                    Form::Postfix {
                        target,
                        tail,
                        targets,
                    } => {
                        let set: BTreeSet<String> = match targets {
                            Some(ks) => ks.iter().cloned().collect(),
                            None => whole.clone(),
                        };
                        n.fields.entry(target.clone()).or_default().extend(set);
                        self.walk(tail, n, &mut Vec::new());
                    }
                }
            }
        }
        for n in r.nodes.values() {
            for (f, types) in &n.fields {
                r.anonymous.extend(types.iter().cloned());
                r.fields.insert(f.clone());
            }
            r.anonymous.extend(n.children.iter().cloned());
        }
        r.anonymous.retain(|t| !r.named.contains(t));
        for e in &self.extras {
            if let Rule::Sym(n) = e {
                if !is_hidden(n) {
                    r.extras.insert(n.clone());
                }
            }
        }
        r
    }

    /// The node types a rule produces at its top level — what a field
    /// holding it can hold.
    fn produces(&self, r: &Rule) -> BTreeSet<String> {
        self.produces_in(r, &mut Vec::new())
    }

    fn produces_in(&self, r: &Rule, seen: &mut Vec<String>) -> BTreeSet<String> {
        let mut n = NodeType::default();
        self.walk(r, &mut n, seen);
        let mut out = n.children;
        for types in n.fields.into_values() {
            out.extend(types);
        }
        out
    }

    /// A named rule's body, spliced into the node being walked.
    fn walk_def(&self, name: &str, out: &mut NodeType, seen: &mut Vec<String>) {
        if seen.iter().any(|s| s == name) {
            return;
        }
        seen.push(name.to_string());
        if let Some(d) = self.def(name) {
            match &d.body {
                // a visible rule whose whole body is one literal is
                // that token: tree-sitter names the token for the rule
                // and states no child under it
                Body::Rule(r) if !is_hidden(name) && sole_literal(r).is_some() => {}
                Body::Rule(r) => self.walk(r, out, seen),
                Body::Climb(c) => {
                    self.walk(&c.primary, out, seen);
                    for op in &c.ops {
                        if op_prints(op.form.text()) {
                            out.children.insert(op.node.clone());
                        }
                    }
                }
            }
        }
        seen.pop();
    }

    /// One rule, collecting the fields it states and the nodes standing
    /// under it. A hidden rule splices, as tree-sitter splices it.
    fn walk(&self, r: &Rule, out: &mut NodeType, seen: &mut Vec<String>) {
        match r {
            Rule::Str(s) => {
                out.children.insert(s.clone());
            }
            Rule::Alias(_, name) => {
                out.children.insert(name.clone());
            }
            Rule::Sym(n) => match is_hidden(n) {
                true => self.walk_def(n, out, seen),
                false => {
                    out.children.insert(n.clone());
                }
            },
            Rule::Without(ex) => {
                // the expression rule with those operator nodes left
                // out, which is the rule the printer writes as an
                // exclusion copy with every node aliased back
                let mut inner = NodeType::default();
                self.walk_def(&ex.expr, &mut inner, seen);
                for node in &ex.excluded {
                    inner.children.remove(node);
                }
                out.children.extend(inner.children);
                for (f, types) in inner.fields {
                    out.fields.entry(f).or_default().extend(types);
                }
            }
            Rule::Field(name, inner) => {
                let types = self.produces_in(inner, seen);
                out.fields.entry(name.clone()).or_default().extend(types);
            }
            Rule::Token(inner) | Rule::Immediate(inner) => {
                // one token: a bare literal keeps its text, and anything
                // longer reaches a query through the rule that holds it
                if let Rule::Str(s) = &**inner {
                    out.children.insert(s.clone());
                }
            }
            Rule::Seq(rs) | Rule::Choice(rs) => rs.iter().for_each(|r| self.walk(r, out, seen)),
            Rule::Repeat(inner)
            | Rule::Repeat1(inner)
            | Rule::Optional(inner)
            | Rule::Prec(_, inner)
            | Rule::PrecLeft(_, inner)
            | Rule::PrecRight(_, inner)
            | Rule::PrecDynamic(_, inner)
            | Rule::Expect(inner, _)
            | Rule::Recover(inner, _) => self.walk(inner, out, seen),
            Rule::Blank
            | Rule::Pat(_)
            | Rule::NotAhead(_)
            | Rule::NotAheadSoft(_)
            | Rule::Ahead(_)
            | Rule::Refuse(..)
            | Rule::Lookahead(_) => {}
        }
    }
}

impl Form {
    /// The text the operator matches beside its operands.
    fn text(&self) -> &Rule {
        match self {
            Form::Prefix { head, .. } => head,
            Form::Infix { op, .. } => op,
            Form::Postfix { tail, .. } => tail,
        }
    }
}

/// The one literal a rule is, where the rule is nothing else.
fn sole_literal(r: &Rule) -> Option<&str> {
    match r {
        Rule::Str(s) => Some(s),
        Rule::Token(inner) | Rule::Immediate(inner) => sole_literal(inner),
        _ => None,
    }
}

/// Whether an operator's text reaches tree-sitter at all: an operator
/// whose text is the interpreter's alone — a refusal — builds no node.
/// This mirrors what [`crate::print()`] writes.
fn op_prints(r: &Rule) -> bool {
    match r {
        Rule::Seq(rs) => rs.iter().any(prints),
        r => prints(r),
    }
}

/// Whether a rule prints as anything at all.
fn prints(r: &Rule) -> bool {
    match r {
        Rule::NotAhead(_) | Rule::NotAheadSoft(_) | Rule::Ahead(_) | Rule::Refuse(..) => false,
        Rule::Choice(rs) => rs.iter().any(prints),
        Rule::Repeat(r)
        | Rule::Repeat1(r)
        | Rule::Optional(r)
        | Rule::Prec(_, r)
        | Rule::PrecLeft(_, r)
        | Rule::PrecRight(_, r)
        | Rule::PrecDynamic(_, r)
        | Rule::Token(r)
        | Rule::Immediate(r)
        | Rule::Field(_, r)
        | Rule::Alias(r, _)
        | Rule::Expect(r, _)
        | Rule::Recover(r, _) => prints(r),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rule::{def, field, optional, repeat, seq, sym};

    /// A grammar small enough to check by hand: a document of locals and
    /// calls, a local binding a `pattern` to a `value`, a call of one name.
    fn grammar() -> Grammar {
        Grammar {
            name: "tiny".into(),
            rules: vec![
                def("document", "", repeat(sym("_item"))),
                def(
                    "_item",
                    "",
                    crate::rule::choice(vec![sym("local"), sym("call")]),
                ),
                def(
                    "local",
                    "",
                    seq(vec![
                        field("pattern", sym("identifier")),
                        ":=".into(),
                        field(
                            "value",
                            crate::rule::choice(vec![sym("identifier"), sym("call")]),
                        ),
                    ]),
                ),
                def(
                    "call",
                    "",
                    seq(vec![
                        field("function", sym("identifier")),
                        "(".into(),
                        optional(sym("identifier")),
                        ")".into(),
                    ]),
                ),
                def("identifier", "", "x".into()),
            ],
            ..Grammar::default()
        }
    }

    /// The roster states every visible node, each node's fields with the
    /// types they hold, the children outside a field, and the tokens.
    #[test]
    fn the_roster_is_the_grammar_read_as_node_types() {
        let r = grammar().roster();
        let named: Vec<&str> = r.named.iter().map(String::as_str).collect();
        assert_eq!(named, ["call", "document", "identifier", "local"]);
        let local = &r.nodes["local"];
        assert_eq!(
            local.fields["pattern"].iter().collect::<Vec<_>>(),
            ["identifier"]
        );
        assert_eq!(
            local.fields["value"].iter().collect::<Vec<_>>(),
            ["call", "identifier"]
        );
        assert_eq!(local.children.iter().collect::<Vec<_>>(), [":="]);
        let call = &r.nodes["call"];
        assert_eq!(
            call.children.iter().collect::<Vec<_>>(),
            ["(", ")", "identifier"]
        );
        assert!(r.anonymous.contains(":=") && r.anonymous.contains("("));
        assert!(
            r.nodes["identifier"].children.is_empty(),
            "a one-literal rule is a token"
        );
    }
}
