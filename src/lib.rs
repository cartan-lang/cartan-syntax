//! Cartan's source grammar and concrete syntax tree (CST).
//!
//! A CST retains grammar nodes, punctuation, field names, comments, and UTF-8
//! byte spans. This bootstrap uses the established Cartan grammar directly;
//! the same grammar generates editor tooling. It performs no name resolution,
//! type checking, graph construction or evaluation. The [`ast`] module adds
//! normalized source constructs for the numerical workload subset.
//!
//! Grammar acceptance alone does not establish valid syntax forms. The AST
//! layer checks comparison/range chains and bodies requiring one result, and
//! explicitly rejects constructs outside its supported subset. The CST API
//! remains available for broader grammar inspection and editor recovery.

pub mod ast;
pub mod diagnostic;
pub mod editors;
pub mod format;
pub mod grammar;
mod lexer;
pub mod literal;
pub mod prompt;
pub mod selection;

pub use diagnostic::{Comprehension, Diagnostic, DiagnosticKind, Field, Rule, Span, Unclosed};
pub use lexer::{KEYWORDS, LOCKED, NAMESPACE, PARAM, PERIODIC, WHEN};
pub use treegram::Node;

/// **The deepest a syntax tree may nest**: the nodes on the longest path from
/// its root to a token, the root and the token included
/// ([`Node::height`]). Text that nests deeper is
/// [`DiagnosticKind::TooDeep`] on every entry point, before parsing can
/// exhaust the stack, so a tree that reaches a consumer is never deeper; a
/// binding such as `x = ((1))` takes four levels besides its parentheses
/// (the document, the binding, the number and its token). The depth bounds
/// the stack that parsing, normalization and any recursive walk of a tree
/// take, and is chosen to be safe on a 2 MB thread in a debug build.
pub const MAX_DEPTH: usize = 96;

/// Source text, its concrete syntax tree, and recoverable grammar diagnostics.
#[derive(Clone, Debug)]
pub struct SyntaxTree {
    pub source: String,
    pub root: Node,
    pub diagnostics: Vec<Diagnostic>,
}

impl SyntaxTree {
    /// Whether the grammar reported diagnostics or produced an error node.
    pub fn has_errors(&self) -> bool {
        !self.diagnostics.is_empty() || self.root.has_error()
    }

    /// The source slice covered by a node, when its span belongs to this text.
    pub fn text(&self, node: &Node) -> Option<&str> {
        self.source.get(node.start..node.end)
    }
}

/// Whether `node` is a braced kind's bare `None` member, which is never a
/// member: it is the absence alternative of the annotated member before it,
/// or refused where it follows none. `None` is a name like any other, so this
/// is the one place its spelling decides that reading.
pub(crate) fn absence(node: &Node, source: &str) -> bool {
    node.kind == "kind_member"
        && node.child("type").is_none()
        && node
            .child("name")
            .is_some_and(|name| name.text(source) == "None")
}

/// Parse a complete document against the shared source-file grammar.
pub fn parse_document(source: &str) -> SyntaxTree {
    parse(source, "source_file")
}

/// Parse one expression, preserving offsets in the supplied source text.
pub fn parse_expression(source: &str) -> SyntaxTree {
    parse(source, "_expression")
}

fn parse(source: &str, entry: &str) -> SyntaxTree {
    let parsed = treegram::parse(grammar::grammar(), source, entry, MAX_DEPTH);
    SyntaxTree {
        source: source.to_owned(),
        root: parsed.root,
        diagnostics: parsed.diags.into_iter().map(Diagnostic::from_raw).collect(),
    }
}
