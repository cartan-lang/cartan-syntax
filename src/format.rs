//! Deterministic whitespace formatting of source documents.

use crate::{ast, parse_document, Node, Span};
use std::collections::HashMap;

/// A document that could not be formatted safely.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormatError {
    /// The original document has grammar or source-form diagnostics, including
    /// constructs outside the supported source AST.
    Syntax(Vec<ast::Error>),
    /// The proposed spacing changed a written token or its parse structure.
    /// The span is in the original document.
    ChangedSyntax { span: Span },
}

/// Format a source document.
///
/// Only whitespace between written tokens changes: no token and no line break
/// is added or removed, except that adjacent top-level functions are separated
/// by one blank line. Literal and comment text is kept as written, and so are
/// CRLF line ends.
///
/// - Spacing within a line is fixed per token: one space around binary
///   operators, `=` included, none inside brackets or before `,`
///   and `:`, and none around `^` or the `|` of a type. Nothing is padded
///   to line up with another line.
/// - Each line is indented from the line that opened the bracket around it,
///   four columns a level; a line that continues an unfinished one is
///   indented one level more.
/// - An operator that opens a line continues the expression above. The
///   operator lines of a chain stand one level past the line its first
///   operand begins on. A sign that leads the first term, after an
///   unfinished line or an opening bracket, stands with them instead, one
///   space from its term, so a sum written one term to a line reads
///   `    + a` / `    + b` / `    - c`.
/// - `else` that opens a line stands under an `if` that begins its line,
///   and one level past the line of an `if` written within one.
/// - An `else{` arm after a newline-separated match arm keeps its adjacency
///   where a space would turn the separator into a continuation.
///
/// The work is linear in the document, times the bracket depth.
/// Formatting requires a document that the source AST accepts, and returns a
/// separate string only after the formatted text parses to the same concrete
/// syntax, apart from its byte positions and the indentation that a
/// line-opening operator carries.
pub fn format_document(source: &str) -> Result<String, FormatError> {
    let original = parse_document(source);
    ast::check_document(&original).map_err(FormatError::Syntax)?;

    let formatted = write(source, &original.root);
    if formatted == source {
        return Ok(formatted);
    }

    let reparsed = parse_document(&formatted);
    if let Some(span) = first_change(&original.root, &reparsed.root, source, &formatted) {
        return Err(FormatError::ChangedSyntax { span });
    }
    if reparsed.has_errors() {
        return Err(FormatError::ChangedSyntax {
            span: span(&original.root),
        });
    }
    Ok(formatted)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Spacing {
    Plain,
    Comment,
    Prefix,
    Suffix,
    Tight,
    Open,
    AttachedOpen,
    Close,
    OpenBrace,
    CloseBrace,
    Range { start: bool, end: bool },
}

impl Spacing {
    fn of(node: &Node, parent: &Node, source: &str) -> Self {
        if node.extra {
            return Self::Comment;
        }
        if node.named {
            return Self::Plain;
        }
        match node.kind.as_str() {
            "(" if matches!(
                parent.kind.as_str(),
                "parameter_list" | "argument_list" | "variant_arguments"
            ) =>
            {
                Self::AttachedOpen
            }
            "(" if matches!(parent.kind.as_str(), "match_arm" | "step_arm")
                && parent.child("variant").is_some() =>
            {
                Self::AttachedOpen
            }
            "[" if parent.kind == "subscript" => Self::AttachedOpen,
            "<" if parent.kind == "fiber_type" => Self::AttachedOpen,
            ">" if parent.kind == "fiber_type" => Self::Close,
            "(" | "[" => Self::Open,
            ")" | "]" => Self::Close,
            "{" => Self::OpenBrace,
            "}" => Self::CloseBrace,
            "+" | "-" if parent.kind == "unary_expression" => Self::Prefix,
            "|" if matches!(parent.kind.as_str(), "type_annotation" | "member_type")
                || absence(node, parent, source) =>
            {
                Self::Tight
            }
            "^" if parent.kind == "binary_expression" => Self::Tight,
            ":" if node.field.as_deref() == Some("operator") => Self::Plain,
            // a command's colon stands against its name, as a sign does
            ":" if matches!(parent.kind.as_str(), "command" | "set_command") => Self::Prefix,
            ":" | "," | ";" | "?" => Self::Suffix,
            "::" => Self::Tight,
            _ if parent.kind == "primes" => Self::Tight,
            ".." | "..=" => Self::Range {
                start: parent
                    .child("left")
                    .or_else(|| parent.child("start"))
                    .is_some(),
                end: parent
                    .child("right")
                    .or_else(|| parent.child("end"))
                    .or_else(|| parent.child("axis"))
                    .is_some(),
            },
            _ => Self::Plain,
        }
    }

    fn opens(self) -> bool {
        matches!(self, Self::Open | Self::AttachedOpen | Self::OpenBrace)
    }

    fn closes(self) -> bool {
        matches!(self, Self::Close | Self::CloseBrace)
    }

    fn space_after(self, right: Self) -> bool {
        if right == Self::Comment {
            return true;
        }
        !matches!(
            self,
            Self::Prefix
                | Self::Tight
                | Self::Open
                | Self::AttachedOpen
                | Self::Range { end: true, .. }
        ) && !matches!(
            right,
            Self::Suffix
                | Self::Tight
                | Self::AttachedOpen
                | Self::Close
                | Self::Range { start: true, .. }
        ) && (self, right) != (Self::OpenBrace, Self::CloseBrace)
    }
}

/// Whether a braced kind's bar is the absence alternative of the member
/// before it rather than a Sum's separator: the member after it is a bare
/// `None`, which source normalization reads the same way.
fn absence(bar: &Node, parent: &Node, source: &str) -> bool {
    parent.kind == "kind_type"
        && parent
            .children
            .iter()
            .skip_while(|child| !std::ptr::eq(*child, bar))
            .skip(1)
            .find(|child| !child.extra && child.kind != "\n")
            .is_some_and(|member| crate::absence(member, source))
}

/// One written token, comment or newline, in source order.
struct Leaf<'a> {
    node: &'a Node,
    parent: &'a Node,
    /// The source between the leaf before it and this one.
    gap: &'a str,
    /// For a newline: the line it ends has not finished, so the next line
    /// continues it.
    unfinished: bool,
    /// For a newline: one blank line follows it, whatever was written.
    separate: bool,
    /// For the `if` and `else` of a conditional: where the first
    /// conditional of its `else if` chain starts in the source.
    chain: Option<usize>,
}

/// The leaves of `parent` in order, with the newlines between adjacent
/// functions reduced to the one that a blank line follows.
fn leaves<'a>(
    source: &'a str,
    parent: &'a Node,
    chain: Option<usize>,
    end: &mut usize,
    out: &mut Vec<Leaf<'a>>,
) {
    let mut separator = None;
    if parent.kind == "source_file" {
        let items: Vec<_> = parent
            .children
            .iter()
            .enumerate()
            .filter(|(_, node)| {
                !node.extra && !matches!(node.kind.as_str(), "\n" | "doc_declaration")
            })
            .collect();
        separator = Some(
            items
                .windows(2)
                .filter(|pair| {
                    pair.iter()
                        .all(|(_, node)| node.kind == "function_definition")
                })
                .filter_map(|pair| {
                    let start = pair[0].0 + 1;
                    let end = pair[1].0;
                    (start..end).find(|&at| parent.children[at].kind == "\n")
                })
                .collect::<Vec<_>>(),
        );
    }
    let mut at = 0;
    while at < parent.children.len() {
        let node = &parent.children[at];
        let separate = separator
            .as_ref()
            .is_some_and(|starts| starts.contains(&at));
        if separate
            || node.children.is_empty()
            || node.extra
            || matches!(
                node.kind.as_str(),
                "string" | "triple_string" | "template_string"
            )
        {
            // a newline after a token that wants more leaves its line
            // unfinished: an operator, `=`, a keyword. After an item, an
            // opener or a comma it separates.
            // So does any newline in a form that holds no items, as before
            // the brace of `fn(x)` or the `for` of a `reduce`.
            let before = || {
                let before = parent.children[..at].iter().rev();
                before.filter(|before| !before.extra && before.kind != "\n")
            };
            let spacing = |node| Spacing::of(node, parent, source);
            let holds_items =
                || parent.kind == "source_file" || before().any(|before| spacing(before).opens());
            let unfinished = node.kind == "\n"
                && before().next().is_some_and(|last| {
                    let spacing = spacing(last);
                    !holds_items()
                        || !last.named
                            && last.children.is_empty()
                            && !spacing.opens()
                            && !spacing.closes()
                            && spacing != Spacing::Suffix
                });
            out.push(Leaf {
                node,
                parent,
                gap: &source[*end..node.start],
                unfinished,
                separate,
                chain: conditional(&parent.kind).then_some(chain).flatten(),
            });
            *end = node.end;
            if separate {
                while parent
                    .children
                    .get(at + 1)
                    .is_some_and(|next| next.kind == "\n")
                {
                    at += 1;
                    *end = parent.children[at].end;
                }
            }
        } else {
            let after_else = conditional(&parent.kind)
                && parent.children[..at]
                    .iter()
                    .rev()
                    .find(|before| !before.extra && before.kind != "\n")
                    .is_some_and(|before| before.kind == "else");
            let chain = match conditional(&node.kind) {
                true if after_else => chain,
                true => Some(node.start),
                false => None,
            };
            leaves(source, node, chain, end, out);
        }
        at += 1;
    }
}

/// Whether a node is an `if` with an `else` chain: a conditional
/// expression, or a step's `if`, whose `else` lines align alike.
fn conditional(kind: &str) -> bool {
    matches!(kind, "conditional_expression" | "step_if")
}

/// What a bracket holds: where the items inside it are indented, where
/// the line that opened it is, and where the operators of the chain being
/// written inside it stand.
struct Frame {
    inside: usize,
    line: usize,
    operators: Option<usize>,
}

/// How the line being started relates to the one above it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Line {
    /// Not at the start of a line.
    Within,
    /// A fresh item.
    Item,
    /// The line above had not finished.
    Continued,
}

const INDENT: usize = 4;

/// The document written out.
fn write(source: &str, root: &Node) -> String {
    let mut end = 0;
    let mut written = Vec::new();
    leaves(source, root, None, &mut end, &mut written);
    let mut writer = Writer {
        source,
        leaves: written,
        output: String::with_capacity(source.len()),
        previous: None,
        frames: vec![Frame {
            inside: 0,
            line: 0,
            operators: None,
        }],
        line: Line::Item,
        spaced: false,
        conditionals: HashMap::new(),
        operand: None,
    };
    for at in 0..writer.leaves.len() {
        writer.leaf(at);
    }
    writer.output
}

struct Writer<'a> {
    source: &'a str,
    leaves: Vec<Leaf<'a>>,
    output: String,
    previous: Option<(&'a str, Spacing)>,
    frames: Vec<Frame>,
    line: Line,
    /// A space follows the leaf just written whatever its spacing says.
    spaced: bool,
    /// Where an `else` that opens a line stands, for each `else if` chain.
    conditionals: HashMap<usize, usize>,
    /// After an operator that opens a line and ends it too: where its
    /// operand stands on the next line, one level past it.
    operand: Option<usize>,
}

/// The operator of a token that opens a line and continues the one above:
/// its leading newlines, the operator, and whether a newline ends it.
fn continuation(text: &str) -> Option<(&str, &str, bool)> {
    let operator = text.trim_start_matches(['\n', ' ', '\t', '\r']);
    let lead = &text[..text.len() - operator.len()];
    lead.contains('\n').then(|| {
        (
            lead,
            operator.trim_end_matches(['\n', ' ', '\t', '\r']),
            operator.ends_with('\n'),
        )
    })
}

impl<'a> Writer<'a> {
    fn column(&self) -> usize {
        let line = self.output.rfind('\n').map_or(0, |at| at + 1);
        self.output[line..].chars().count()
    }

    /// The indentation of the line being written.
    fn indentation(&self) -> usize {
        let line = self.output.rfind('\n').map_or(0, |at| at + 1);
        self.output[line..]
            .chars()
            .take_while(|character| *character == ' ')
            .count()
    }

    /// The spacing of the written token before the leaf `at`, if any.
    fn before(&self, at: usize) -> Option<Spacing> {
        self.leaves[..at]
            .iter()
            .rev()
            .find(|before| !before.node.extra && before.node.kind != "\n")
            .map(|before| Spacing::of(before.node, before.parent, self.source))
    }

    /// The operator that opens the next line at this nesting, where that
    /// line continues an expression beginning at the leaf `at`.
    fn chain_after(&self, at: usize) -> Option<&'a str> {
        let mut nesting = 0usize;
        for (offset, leaf) in self.leaves[at..].iter().enumerate() {
            let spacing = Spacing::of(leaf.node, leaf.parent, self.source);
            if spacing.closes() {
                nesting = nesting.checked_sub(1)?;
            }
            if nesting == 0 && offset > 0 {
                let text = leaf.node.text(self.source);
                if let Some((_, operator, _)) = continuation(text) {
                    return (leaf.parent.kind == "binary_expression"
                        && leaf.parent.start == self.leaves[at].node.start)
                        .then_some(operator);
                }
                if leaf.node.kind == "\n" || leaf.gap.contains('\n') {
                    return None;
                }
            }
            nesting += usize::from(spacing.opens());
        }
        None
    }

    /// End a line as the source ends the one before this token. A comment
    /// holds the carriage return of its line.
    fn end_line(&mut self, node: &Node) {
        if self.source[..node.start].ends_with('\r') && !self.output.ends_with('\r') {
            self.output.push('\r');
        }
        self.output.push('\n');
    }

    fn indent(&mut self, width: usize) {
        for _ in 0..width {
            self.output.push(' ');
        }
        self.line = Line::Within;
    }

    /// A tight fallback arm after a braced arm may use a separate newline.
    /// A space before its brace would let `else` consume that separator.
    fn keep_else_brace_adjacent(&self, at: usize) -> bool {
        let brace = &self.leaves[at];
        if brace.node.kind != "{" || !brace.gap.is_empty() {
            return false;
        }
        let [before @ .., newline, otherwise] = &self.leaves[..at] else {
            return false;
        };
        matches!(otherwise.parent.kind.as_str(), "else_arm" | "step_else")
            && otherwise.node.text(self.source) == "else"
            && newline.node.kind == "\n"
            && before
                .iter()
                .rev()
                .skip_while(|leaf| leaf.node.kind == "\n")
                .find(|leaf| !leaf.node.extra)
                .is_some_and(|leaf| leaf.node.kind == "}")
    }

    fn leaf(&mut self, at: usize) {
        let leaf = &self.leaves[at];
        let (node, parent) = (leaf.node, leaf.parent);
        let (unfinished, separate, chain) = (leaf.unfinished, leaf.separate, leaf.chain);
        let text = node.text(self.source);
        let spacing = Spacing::of(node, parent, self.source);
        let closed = spacing
            .closes()
            .then(|| (self.frames.len() > 1).then(|| self.frames.pop()).flatten())
            .flatten();
        let top = self.frames.last().expect("the document's frame");
        let (inside, operators) = (top.inside, top.operators);
        let mut written = text;
        if node.kind == "\n" {
            self.end_line(node);
            if separate {
                self.end_line(node);
            }
            self.line = if unfinished {
                Line::Continued
            } else {
                Line::Item
            };
            if !unfinished {
                self.operand = None;
            }
            self.previous = Some((text, spacing));
            return;
        }
        let mut ends_line = false;
        if let Some((lead, operator, newline)) = continuation(text) {
            // the newlines the token carries, without their indentation
            for _ in lead.matches('\n') {
                self.end_line(node);
            }
            let fresh = self
                .before(at)
                .is_none_or(|before| before.opens() || before == Spacing::Suffix);
            let width = if node.kind == "else" && conditional(&parent.kind) {
                chain
                    .and_then(|chain| self.conditionals.get(&chain).copied())
                    .unwrap_or(inside)
            } else if fresh || node.kind == "else" {
                inside
            } else {
                operators.unwrap_or(inside + INDENT)
            };
            self.indent(width);
            written = operator;
            ends_line = newline;
            // an operand on the next line goes one level past the operator
            let mut below = self.leaves[at + 1..].iter();
            let next = below.find(|leaf| !leaf.node.extra);
            let alone = newline || next.is_some_and(|leaf| leaf.node.kind == "\n");
            self.operand = alone.then_some(width + INDENT);
        } else if self.line != Line::Within {
            let width = if let Some(frame) = &closed {
                frame.line
            } else {
                let base = match self.line {
                    Line::Continued => self.operand.unwrap_or(inside + INDENT),
                    _ => inside,
                };
                // the operator lines of a chain stand one level past the
                // line its first operand begins; a sign that leads that
                // operand, after an unfinished line or an opening bracket,
                // stands with them instead, one space from its term
                let operator = (!node.extra).then(|| self.chain_after(at)).flatten();
                let sign = spacing == Spacing::Prefix
                    && matches!(text, "+" | "-")
                    && (self.line == Line::Continued || self.before(at).is_none_or(Spacing::opens));
                // a continued line that begins no chain keeps the one above
                if !node.extra && (self.line == Line::Item || operator.is_some()) {
                    self.frames.last_mut().expect("a frame").operators =
                        operator.map(|_| if sign { base } else { base + INDENT });
                }
                if operator.is_some() && sign {
                    self.spaced = true;
                }
                base
            };
            self.indent(width);
        } else if !self.keep_else_brace_adjacent(at) {
            match self.previous {
                Some((last, previous))
                    if !last.ends_with([' ', '\t', '\r', '\n'])
                        && (std::mem::take(&mut self.spaced) || previous.space_after(spacing)) =>
                {
                    self.output.push(' ');
                }
                _ => {}
            }
        }
        if node.kind == "if" && conditional(&parent.kind) {
            if let Some(chain) = chain {
                let (column, indentation) = (self.column(), self.indentation());
                let width = if column == indentation {
                    column
                } else {
                    indentation + INDENT
                };
                self.conditionals.entry(chain).or_insert(width);
            }
        }
        self.output.push_str(written);
        self.previous = Some((written, spacing));
        if ends_line {
            self.output.push('\n');
            self.line = Line::Continued;
        }
        if spacing.opens() {
            let line = self.indentation();
            self.frames.push(Frame {
                inside: line + INDENT,
                line,
                operators: None,
            });
        }
    }
}

fn span(node: &Node) -> Span {
    Span {
        start: node.start,
        end: node.end,
    }
}

fn first_change(before: &Node, after: &Node, source: &str, formatted: &str) -> Option<Span> {
    if before.kind != after.kind
        || before.field != after.field
        || before.named != after.named
        || before.extra != after.extra
    {
        return Some(span(before));
    }
    if before.children.is_empty() && before.kind != "source_file" {
        // a token that opens a line carries that line's indentation, which
        // is the formatter's to choose
        let written = |text: &'_ str| -> String {
            match continuation(text) {
                Some((lead, operator, _)) if !before.named && operator == before.kind => {
                    "\n".repeat(lead.matches('\n').count()) + operator
                }
                _ => text.to_string(),
            }
        };
        return (written(before.text(source)) != written(after.text(formatted)))
            .then(|| span(before));
    }
    // Document-level separators may change count, and a newline behind an
    // operator may belong to its token or follow it. Other newlines inside
    // a function or expression remain part of its exact concrete syntax.
    fn children(node: &Node) -> Vec<&Node> {
        let free = matches!(
            node.kind.as_str(),
            "source_file" | "binary_expression" | "but_expression"
        );
        let kept = |child: &&Node| !free || child.kind != "\n";
        node.children.iter().filter(kept).collect()
    }
    let old = children(before);
    let new = children(after);
    if old.len() != new.len() {
        return Some(span(before));
    }
    old.into_iter()
        .zip(new)
        .find_map(|(before, after)| first_change(before, after, source, formatted))
}
