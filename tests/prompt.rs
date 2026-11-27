use cartan_syntax::prompt::{completeness, highlight, Completeness, HighlightClass};

#[test]
fn prompt_text_is_complete_waiting_or_invalid() {
    use Completeness::*;
    for (text, expected) in [
        ("", Complete),
        ("x = 1\n", Complete),
        ("1 + 2", Complete),
        ("main =", Incomplete),
        ("main = [1, 2", Incomplete),
        ("f(x) = {\n  y := x\n", Incomplete),
        ("step { x <- 1", Incomplete),
        ("step { x <- 1 }", Complete),
        ("step {\n  match o {\n    ok(v) { x <- v }\n", Incomplete),
        (
            "step {\n  match o {\n    retry {\n      :set c =",
            Incomplete,
        ),
        (
            "step { match o { ok(v) { x <- v }, retry { :set c = 1 } } }",
            Complete,
        ),
        ("step { match o { retry { :set c 1 } } }", Invalid),
        ("x = for i in ..0..10 { i }", Complete),
        ("x = for i in ..0..10 { i", Incomplete),
        ("x = for i in ..0..10 { i ]", Invalid),
        // An unfinished call waits for its `)`; it is not a refused call head.
        ("x = f(1", Incomplete),
        ("x = f(", Incomplete),
        ("x = = 2", Invalid),
        ("x = [1, 2)", Invalid),
        ("x = 1 2", Invalid),
        // A bad line stays invalid when a later line, read after it, waits.
        ("x = 1 2\ny = (", Invalid),
        // Documentation waits for its closing delimiter, wherever it stands.
        ("\"\"\"", Incomplete),
        ("\"\"\"\nThe radius", Incomplete),
        ("\"\"\"The radius\nof a face", Incomplete),
        ("x = 1\n\"\"\"\nThe radius\n", Incomplete),
        ("\"\"\"The radius.\"\"\"\nr = 1\n", Complete),
    ] {
        assert_eq!(completeness(text), expected, "{text:?}");
    }
}

#[test]
fn highlighting_colors_partial_text_from_the_grammar_lexis() {
    use HighlightClass::*;
    let text = "step { u <- f(1.5e3, \"a\\\"b\", none) # tail\nx := [true";
    let classes: Vec<(&str, HighlightClass)> = highlight(text)
        .iter()
        .map(|h| (&text[h.span.start..h.span.end], h.class))
        .collect();
    assert_eq!(
        classes,
        [
            ("step", Keyword),
            ("{", Punctuation),
            ("u", Name),
            ("<-", Operator),
            ("f", Function),
            ("(", Punctuation),
            ("1.5e3", Number),
            (",", Punctuation),
            ("\"a\\\"b\"", String),
            (",", Punctuation),
            ("none", Constant),
            (")", Punctuation),
            ("# tail", Comment),
            ("x", Name),
            (":=", Operator),
            ("[", Punctuation),
            ("true", Constant),
        ]
    );
    let range = highlight("0..10");
    assert_eq!(
        range.iter().map(|h| h.class).collect::<Vec<_>>(),
        [Number, Operator, Number]
    );
    // A lock clause's words are keywords, though only the clause spells them.
    let text = "(locked when c)";
    assert_eq!(
        highlight(text)
            .iter()
            .map(|h| (&text[h.span.start..h.span.end], h.class))
            .collect::<Vec<_>>(),
        [
            ("(", Punctuation),
            ("locked", Keyword),
            ("when", Keyword),
            ("c", Name),
            (")", Punctuation),
        ]
    );
    // Unfinished documentation colors as a string to the end of the text.
    let text = "\"\"\"\nThe radius \"of\" a\n# face";
    assert_eq!(
        highlight(text)
            .iter()
            .map(|h| (h.span.start, h.span.end, h.class))
            .collect::<Vec<_>>(),
        [(0, text.len(), String)]
    );
}

#[test]
fn function_heads_and_annotation_names_keep_their_syntax_context() {
    use HighlightClass::*;
    for (text, expected) in [
        (
            "f(x: List<Real>, g: (Real) -> Int) = g(x)",
            vec![
                ("f", Function),
                ("x", Name),
                ("List", Type),
                ("Real", Type),
                ("g", Name),
                ("Real", Type),
                ("Int", Type),
                ("g", Function),
                ("x", Name),
            ],
        ),
        (
            "x: orbit::Body = body",
            vec![("x", Name), ("orbit", Type), ("Body", Type), ("body", Name)],
        ),
        (
            "m = {key: value}",
            vec![("m", Name), ("key", Name), ("value", Name)],
        ),
        (
            "f'(x) + ns::g(",
            vec![("f", Function), ("x", Name), ("ns", Name), ("g", Function)],
        ),
        (
            "bad = = 2\ny: Real = 1",
            vec![("bad", Name), ("y", Name), ("Real", Type)],
        ),
    ] {
        let names: Vec<_> = highlight(text)
            .iter()
            .filter(|h| matches!(h.class, Name | Function | Type))
            .map(|h| (&text[h.span.start..h.span.end], h.class))
            .collect();
        assert_eq!(names, expected, "{text}");
    }
}

/// In braces `| None` is an absence alternative, colored as the type it is
/// in any other annotation; a member named `None` stays a name.
#[test]
fn an_absence_alternative_in_braces_is_a_type() {
    use HighlightClass::*;
    for (text, expected) in [
        (
            "x: Int|None = none",
            vec![("x", Name), ("Int", Type), ("None", Type)],
        ),
        (
            "kind P = {x: Int|None}",
            vec![("P", Name), ("x", Name), ("Int", Type), ("None", Type)],
        ),
        (
            "kind O = {ok: Int|None | retry}",
            vec![
                ("O", Name),
                ("ok", Name),
                ("Int", Type),
                ("None", Type),
                ("retry", Name),
            ],
        ),
        (
            "kind P = {None: Int}",
            vec![("P", Name), ("None", Name), ("Int", Type)],
        ),
    ] {
        let names: Vec<_> = highlight(text)
            .iter()
            .filter(|h| matches!(h.class, Name | Function | Type))
            .map(|h| (&text[h.span.start..h.span.end], h.class))
            .collect();
        assert_eq!(names, expected, "{text}");
    }
}
