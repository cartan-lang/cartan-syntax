use cartan_syntax::ast::{self, *};
use cartan_syntax::Span;

fn expression(source: &str) -> Expr {
    let expression =
        ast::parse_expression(source).unwrap_or_else(|errors| panic!("{source:?}: {errors:?}"));
    assert_expr_spans(source, &expression);
    expression
}

fn assert_name_span(source: &str, name: &Name) {
    assert_eq!(
        source.get(name.span.start..name.span.end),
        Some(name.text.as_str())
    );
}

fn assert_key_spans(source: &str, key: &ComponentKey) {
    match key {
        ComponentKey::Name(name) => assert_name_span(source, name),
        ComponentKey::Position(number) => {
            assert_eq!(&source[number.span.start..number.span.end], number.text)
        }
        ComponentKey::Pair { row, column, span } => {
            let text = &source[span.start..span.end];
            assert!(text.starts_with('(') && text.ends_with(')'));
            for number in [row, column] {
                assert_eq!(&source[number.span.start..number.span.end], number.text);
            }
        }
    }
}

fn assert_qualified_spans(source: &str, name: &QualifiedName) {
    assert!(source.get(name.span.start..name.span.end).is_some());
    assert_name_span(source, &name.namespace);
    assert!(!name.members.is_empty());
    for member in &name.members {
        assert_name_span(source, member);
    }
}

fn assert_use_spans(source: &str, import: &Use) {
    match &import.source {
        UseSource::Namespace(name) => assert_name_span(source, name),
        UseSource::File(path) => {
            assert_eq!(&source[path.span.start..path.span.end], path.raw);
        }
    }
    if let Some(selection) = &import.selection {
        assert!(source[selection.span.start..selection.span.end].starts_with("::"));
        match &selection.kind {
            Imports::All { span } => assert_eq!(&source[span.start..span.end], "*"),
            Imports::Names(names) => {
                for name in names {
                    assert_name_span(source, name);
                }
            }
        }
    }
    if let Some(alias) = &import.alias {
        assert_name_span(source, alias);
    }
}

fn assert_pattern_spans(source: &str, pattern: &Pattern) {
    let text = source.get(pattern.span.start..pattern.span.end).unwrap();
    match &pattern.kind {
        PatternKind::Name(name) => assert_name_span(source, name),
        PatternKind::Wildcard => assert_eq!(text, "_"),
        PatternKind::List(patterns) | PatternKind::Site(patterns) => {
            for pattern in patterns {
                assert_pattern_spans(source, pattern);
            }
        }
        PatternKind::Constructor { head, items } => {
            assert_name_span(source, head);
            assert!(text.starts_with(&head.text));
            for pattern in items {
                assert_pattern_spans(source, pattern);
            }
        }
        PatternKind::Components(components) => {
            for component in components {
                assert_key_spans(source, &component.key);
                assert_pattern_spans(source, &component.pattern);
            }
        }
        PatternKind::Entries(entries) => {
            for entry in entries {
                assert_name_span(source, &entry.key);
                if let Some(pattern) = &entry.pattern {
                    assert_pattern_spans(source, pattern);
                }
            }
        }
    }
}

fn assert_variant_spans(source: &str, variants: &[Variant]) {
    for variant in variants {
        assert_name_span(source, &variant.name);
        let written = &source[variant.span.start..variant.span.end];
        assert!(written.starts_with(&variant.name.text));
        if let Some(payload) = &variant.payload {
            assert!(
                variant.span.start < payload.span.start && payload.span.end == variant.span.end
            );
        }
    }
}

fn assert_body_spans(source: &str, body: &Body) {
    assert!(source.get(body.span.start..body.span.end).is_some());
    for item in &body.items {
        match item {
            BodyItem::Local(local) => {
                assert!(source.get(local.span.start..local.span.end).is_some());
                assert_pattern_spans(source, &local.pattern);
                assert_expr_spans(source, &local.value);
            }
            BodyItem::Result(expr) => assert_expr_spans(source, expr),
        }
    }
}

fn assert_expr_spans(source: &str, expr: &Expr) {
    assert!(source.get(expr.span.start..expr.span.end).is_some());
    match &expr.kind {
        ExprKind::Number(_) | ExprKind::Bool(_) => {}
        ExprKind::String(string) => {
            assert_eq!(&source[expr.span.start..expr.span.end], string.raw);
        }
        ExprKind::Template(template) => {
            let mut previous_end = expr.span.start;
            for piece in &template.pieces {
                let piece_span = match piece {
                    Piece::Text(text) => {
                        assert_eq!(&source[text.span.start..text.span.end], text.raw);
                        assert!(!text.value.is_empty());
                        text.span
                    }
                    Piece::Hole(hole) => {
                        let written = &source[hole.span.start..hole.span.end];
                        assert!(written.starts_with('{') && written.ends_with('}'));
                        assert_expr_spans(source, &hole.expr);
                        if let Some(format) = &hole.format {
                            assert_eq!(
                                &source[format.span.start..format.span.end],
                                format!(":{}", format.raw)
                            );
                        }
                        hole.span
                    }
                };
                assert!(previous_end <= piece_span.start && piece_span.end <= expr.span.end);
                previous_end = piece_span.end;
            }
        }
        ExprKind::Name(name) => assert_name_span(source, name),
        ExprKind::QualifiedName(name) => assert_qualified_spans(source, name),
        ExprKind::Unary { operand, .. } | ExprKind::Periodic(operand) => {
            assert_expr_spans(source, operand)
        }
        ExprKind::Binary { left, right, .. } => {
            assert_expr_spans(source, left);
            assert_expr_spans(source, right);
        }
        ExprKind::If {
            condition,
            consequence,
            alternative,
        } => {
            for expr in [condition, consequence].into_iter().chain(alternative) {
                assert_expr_spans(source, expr);
            }
        }
        ExprKind::None => assert_eq!(&source[expr.span.start..expr.span.end], "none"),
        ExprKind::Default {
            value,
            fallback,
            operator_span,
        } => {
            assert_eq!(&source[operator_span.start..operator_span.end], "??");
            assert_expr_spans(source, value);
            assert_expr_spans(source, fallback);
        }
        ExprKind::Lift { value, mark_span } => {
            assert_eq!(&source[mark_span.start..mark_span.end], "?");
            assert_eq!(mark_span.end, expr.span.end);
            assert_expr_spans(source, value);
        }
        ExprKind::Function { parameters, body } => {
            for parameter in parameters {
                assert_pattern_spans(source, &parameter.pattern);
            }
            assert_expr_spans(source, body);
        }
        ExprKind::Call {
            function,
            arguments,
        } => {
            match function {
                NameRef::Local(name) => assert_name_span(source, name),
                NameRef::Qualified(name) => assert_qualified_spans(source, name),
            }
            for expr in arguments {
                assert_expr_spans(source, expr);
            }
        }
        ExprKind::Apply {
            function,
            arguments,
        } => {
            assert_expr_spans(source, function);
            for expr in arguments {
                assert_expr_spans(source, expr);
            }
        }
        ExprKind::Construct {
            head,
            variant,
            payload,
        } => {
            match head {
                ConstructorHead::Named(NameRef::Local(name)) => assert_name_span(source, name),
                ConstructorHead::Named(NameRef::Qualified(name)) => {
                    assert_qualified_spans(source, name)
                }
                ConstructorHead::Inline { variants, span } => {
                    let written = &source[span.start..span.end];
                    assert!(written.starts_with('(') && written.ends_with(')'));
                    assert_variant_spans(source, variants);
                }
            }
            assert_name_span(source, variant);
            if let Some(payload) = payload {
                assert_expr_spans(source, payload);
            }
        }
        ExprKind::Index { target, indices } => {
            assert_expr_spans(source, target);
            for expr in indices {
                assert_expr_spans(source, expr);
            }
        }
        ExprKind::Projection { key, value } => {
            assert_key_spans(source, key);
            assert_expr_spans(source, value);
        }
        ExprKind::Product(entries) => {
            for entry in entries {
                assert!(source.get(entry.span.start..entry.span.end).is_some());
                assert_key_spans(source, &entry.key);
                assert_expr_spans(source, &entry.value);
            }
        }
        ExprKind::Update {
            base,
            overrides,
            operator_span,
        } => {
            assert_eq!(&source[operator_span.start..operator_span.end], "but");
            assert_expr_spans(source, base);
            assert_expr_spans(source, overrides);
        }
        ExprKind::List(expressions) => {
            for expr in expressions {
                assert_expr_spans(source, expr);
            }
        }
        ExprKind::Range { start, end, .. } => {
            for expr in start.iter().chain(end) {
                assert_expr_spans(source, expr);
            }
        }
        ExprKind::Map(entries) => {
            for entry in entries {
                assert!(source.get(entry.span.start..entry.span.end).is_some());
                let separator = match &entry.key {
                    MapKey::Static(name) => {
                        assert_name_span(source, name);
                        ":"
                    }
                    MapKey::Computed(key) => {
                        assert_expr_spans(source, key);
                        "=>"
                    }
                };
                assert_eq!(
                    &source[entry.separator_span.start..entry.separator_span.end],
                    separator
                );
                assert_expr_spans(source, &entry.value);
            }
        }
        ExprKind::MapJoin {
            left,
            right,
            operator_span,
        } => {
            assert_eq!(&source[operator_span.start..operator_span.end], "<>");
            assert_expr_spans(source, left);
            assert_expr_spans(source, right);
        }
        ExprKind::Merge {
            left,
            right,
            operator_span,
        } => {
            assert_eq!(&source[operator_span.start..operator_span.end], "|");
            assert_expr_spans(source, left);
            assert_expr_spans(source, right);
        }
        ExprKind::Configurable { settings, body } => {
            for atom in settings {
                assert_eq!(
                    &source[atom.operator_span.start..atom.operator_span.end],
                    ":"
                );
                assert_expr_spans(source, &atom.value);
            }
            assert_body_spans(source, body);
        }
        ExprKind::Configure {
            kind,
            target,
            settings,
            operator_span,
        } => {
            assert_eq!(
                &source[operator_span.start..operator_span.end],
                match kind {
                    ConfigureKind::Colon => ":",
                    ConfigureKind::Dot => ".",
                }
            );
            assert_expr_spans(source, target);
            assert_expr_spans(source, settings);
        }
        ExprKind::Body(body) => assert_body_spans(source, body),
        ExprKind::For(comprehension) | ExprKind::Each(comprehension) => {
            assert_pattern_spans(source, &comprehension.binder);
            assert_expr_spans(source, &comprehension.collection);
            assert_expr_spans(source, &comprehension.body);
        }
        ExprKind::Match(written) => {
            assert_expr_spans(source, &written.scrutinee);
            for arm in &written.arms {
                assert_name_span(source, &arm.variant);
                assert!(source[arm.span.start..arm.span.end].starts_with(&arm.variant.text));
                if let Some(payload) = &arm.payload {
                    assert_pattern_spans(source, payload);
                }
                assert_expr_spans(source, &arm.body);
                assert!(arm.body.span.end <= arm.span.end);
                assert!(source[..arm.span.end].ends_with('}'));
            }
            if let Some(otherwise) = &written.otherwise {
                assert!(source[otherwise.span.start..].starts_with("else"));
                assert_expr_spans(source, &otherwise.body);
                assert!(otherwise.body.span.end <= otherwise.span.end);
                assert!(source[..otherwise.span.end].ends_with('}'));
            }
        }
        ExprKind::Reduce(reduction) => {
            assert_name_span(source, &reduction.accumulator);
            assert_pattern_spans(source, &reduction.binder);
            assert_expr_spans(source, &reduction.seed);
            assert_expr_spans(source, &reduction.collection);
            assert_body_spans(source, &reduction.body);
        }
    }
}

#[test]
fn preserves_body_order_and_normalizes_list_patterns_with_original_spans() {
    for (source, pattern_span, name_spans) in [
        ("{ i, j := [10, 2]\n i + j }", (2, 6), [(2, 3), (5, 6)]),
        ("{ [i, j] := [10, 2]\n i + j }", (2, 8), [(3, 4), (6, 7)]),
    ] {
        let expr = expression(source);
        let ExprKind::Body(body) = expr.kind else {
            panic!()
        };
        let [BodyItem::Local(local), BodyItem::Result(_)] = body.items.as_slice() else {
            panic!()
        };
        assert_eq!(
            local.pattern.span,
            Span {
                start: pattern_span.0,
                end: pattern_span.1
            }
        );
        let PatternKind::List(patterns) = &local.pattern.kind else {
            panic!()
        };
        assert_eq!(patterns.len(), 2);
        for ((pattern, name), (start, end)) in patterns.iter().zip(["i", "j"]).zip(name_spans) {
            assert_eq!(
                pattern.kind,
                PatternKind::Name(Name {
                    text: name.into(),
                    span: Span { start, end }
                })
            );
        }
        assert_eq!(
            &source[local.value.span.start..local.value.span.end],
            "[10, 2]"
        );
    }
    let expr = expression("{ i + j\n i, j := [10, 2] }");
    let ExprKind::Body(body) = expr.kind else {
        panic!()
    };
    assert!(matches!(
        body.items.as_slice(),
        [BodyItem::Result(_), BodyItem::Local(_)]
    ));
    let scalar = expression("for i in xs { i }");
    let singleton = expression("for [i] in xs { i }");
    let (ExprKind::For(scalar), ExprKind::For(singleton)) = (scalar.kind, singleton.kind) else {
        panic!()
    };
    assert!(matches!(scalar.binder.kind, PatternKind::Name(_)));
    assert!(matches!(singleton.binder.kind, PatternKind::List(_)));
}

#[test]
fn validates_written_chains_before_removing_grouping() {
    for (source, expected) in [
        ("1 < 2 == 3", FormDiagnosticKind::ComparisonChain),
        ("1 < 2\n== 3", FormDiagnosticKind::ComparisonChain),
        ("1..2..3", FormDiagnosticKind::RangeChain),
        (
            "{ x := 1 }",
            FormDiagnosticKind::BodyResultCount { found: 0 },
        ),
        ("{1\n2}", FormDiagnosticKind::BodyResultCount { found: 2 }),
    ] {
        assert_eq!(
            ast::parse_expression(source).unwrap_err(),
            [Error::Form(FormDiagnostic {
                kind: expected,
                span: Span {
                    start: 0,
                    end: source.len()
                }
            })]
        );
        assert!(!cartan_syntax::parse_expression(source).has_errors());
    }
    for source in ["(1 < 2) == 3", "1 < (2 == 3)", "(1..2)..3", "1..(2..3)"] {
        expression(source);
    }
    let expr = expression("-2^3^4");
    let ExprKind::Unary {
        operator: UnaryOperator::Negate,
        operand,
    } = expr.kind
    else {
        panic!()
    };
    let ExprKind::Binary {
        operator: BinaryOperator::Power,
        right,
        ..
    } = operand.kind
    else {
        panic!()
    };
    assert!(matches!(
        right.kind,
        ExprKind::Binary {
            operator: BinaryOperator::Power,
            ..
        }
    ));
}

#[test]
fn retains_full_grammar_diagnostics_and_incomplete_input() {
    for source in ["param n =", "f(x: ) = 1", "λ = 1", "i, j := [10, 2]"] {
        let cst = cartan_syntax::parse_document(source);
        let expected: Vec<_> = cst
            .diagnostics
            .iter()
            .cloned()
            .map(Error::Grammar)
            .collect();
        let actual = ast::parse_document(source).unwrap_err();
        assert_eq!(actual, expected);
        for error in actual {
            let span = error.span();
            assert!(source.get(span.start..span.end).is_some());
        }
    }
}

#[test]
fn preserves_annotations_site_patterns_and_source_spelling() {
    let source = "# λ\nf((rho, _, pre): Primitive, p: Array<Unknown, 17>) = pre of p[2]\nparam unused: Unknown = 1e99\n";
    let document = ast::parse_document(source).unwrap();
    let ItemKind::Function(function) = &document.items[0].kind else {
        panic!()
    };
    assert_eq!(
        function.name,
        Name {
            text: "f".into(),
            span: Span { start: 5, end: 6 }
        }
    );
    let PatternKind::Site(parts) = &function.parameters[0].pattern.kind else {
        panic!()
    };
    assert_eq!(parts.len(), 3);
    assert!(matches!(parts[1].kind, PatternKind::Wildcard));
    assert_eq!(&source[parts[1].span.start..parts[1].span.end], "_");
    let Some(ParameterAnnotation::Value(annotation)) = &function.parameters[1].annotation else {
        panic!()
    };
    let AnnotationKind::Apply {
        name: NameRef::Local(name),
        arguments,
    } = &annotation.kind
    else {
        panic!()
    };
    assert_eq!(name.text, "Array");
    assert_eq!(
        &source[annotation.span.start..annotation.span.end],
        "Array<Unknown, 17>"
    );
    assert!(
        matches!(&arguments[0], TypeArgument::Type(Annotation { kind: AnnotationKind::Named(NameRef::Local(Name { text, .. })), .. }) if text == "Unknown")
    );
    assert!(
        matches!(&arguments[1], TypeArgument::Number { text, span } if text == "17" && &source[span.start..span.end] == "17")
    );
    let ExprKind::Projection { key, value } = &function.body.kind else {
        panic!()
    };
    assert!(matches!(key, ComponentKey::Name(name) if name.text == "pre"));
    assert!(
        matches!(&value.kind, ExprKind::Index { target, indices } if matches!(&target.kind, ExprKind::Name(name) if name.text == "p") && indices.len() == 1)
    );
    let ItemKind::Binding(binding) = &document.items[1].kind else {
        panic!()
    };
    // Unknown types and machine-nonfinite numeric values are analysis concerns.
    assert_eq!(binding.value.kind, ExprKind::Number("1e99".into()));
}

#[test]
fn unsupported_constructs_and_optional_clauses_are_not_discarded() {
    for source in [
        "use std::* with (x: 1)",
        "fiber Cell<k> = (v: Real)",
        "step { x := 1\n p <- x }",
        "x = reduce a := 0 for i in 0..2 while true { a + i }",
        "x = reduce a := 0 for i in 0..2 : { max_iter: 2 } { a + i }",
        "x = fold a := 0 for i in 0..2 { a + i }",
        "x = reduce a := 0 { a }",
        "x = f'(1)",
        "x = f(:1)",
        "x = (A: Real)(1)",
        "x = (A: Real)(A: 1)",
        "x = { state p := 1\n p }",
        "x = { y <- 1\n y }",
        "namespace a() { x = 1 }",
    ] {
        let cst = cartan_syntax::parse_document(source);
        assert!(
            !cst.has_errors(),
            "test must reach normalization: {source:?}: {:?}",
            cst.diagnostics
        );
        let errors = ast::parse_document(source).expect_err(source);
        assert!(!errors.is_empty());
        for error in errors {
            assert!(
                matches!(
                    &error,
                    Error::Form(FormDiagnostic {
                        kind: FormDiagnosticKind::UnsupportedConstruct { .. },
                        ..
                    })
                ),
                "{source:?}: {error:?}"
            );
            assert!(source.get(error.span().start..error.span().end).is_some());
        }
    }
}

#[test]
fn preserves_ranges_collections_and_reduction_without_interpreting_them() {
    let expr = expression("[0..n periodic, ..=4, 2.., ..]");
    let ExprKind::List(items) = expr.kind else {
        panic!()
    };
    assert_eq!(items.len(), 4);
    assert!(
        matches!(&items[0].kind, ExprKind::Periodic(axis) if matches!(&axis.kind, ExprKind::Range { start: Some(_), end: Some(_), inclusive: false }))
    );
    assert!(matches!(
        items[1].kind,
        ExprKind::Range {
            start: None,
            end: Some(_),
            inclusive: true
        }
    ));
    assert!(matches!(
        items[2].kind,
        ExprKind::Range {
            start: Some(_),
            end: None,
            inclusive: false
        }
    ));
    assert!(matches!(
        items[3].kind,
        ExprKind::Range {
            start: None,
            end: None,
            inclusive: false
        }
    ));
    let expr = expression("reduce a := 0 for j in 0..=n { a + j }");
    let ExprKind::Reduce(reduction) = expr.kind else {
        panic!()
    };
    assert_eq!(reduction.accumulator.text, "a");
    assert!(matches!(&reduction.binder.kind, PatternKind::Name(name) if name.text == "j"));
    assert!(matches!(
        reduction.collection.kind,
        ExprKind::Range {
            inclusive: true,
            ..
        }
    ));
    let expr = expression("for i, [j, _] in [xs, ys] { i + j }");
    let ExprKind::For(comprehension) = expr.kind else {
        panic!()
    };
    assert!(matches!(comprehension.collection.kind, ExprKind::List(_)));
    let PatternKind::List(patterns) = comprehension.binder.kind else {
        panic!()
    };
    assert!(
        matches!(&patterns[1].kind, PatternKind::List(nested) if matches!(nested[1].kind, PatternKind::Wildcard))
    );
}

fn import(source: &str) -> (Use, Span) {
    let mut document =
        ast::parse_document(source).unwrap_or_else(|errors| panic!("{source:?}: {errors:?}"));
    assert_eq!(document.items.len(), 1);
    let item = document.items.pop().unwrap();
    let ItemKind::Use(import) = item.kind else {
        panic!("expected import");
    };
    assert_use_spans(source, &import);
    (import, item.span)
}

#[test]
fn import_heads_aliases_and_selectors_preserve_written_spans() {
    for head in ["std", "\"λ 🐈.cart\""] {
        for tail in ["", " as chosen", "::value", "::{first, second}", "::*"] {
            let source = format!("# π\nuse {head}{tail}\n");
            let (import, item_span) = import(&source);
            assert_eq!(
                &source[item_span.start..item_span.end],
                format!("use {head}{tail}")
            );
            match &import.source {
                UseSource::Namespace(name) => assert_eq!(name.text, "std"),
                UseSource::File(path) => {
                    assert_eq!(path.raw, head);
                    assert_eq!(path.decoded, "λ 🐈.cart");
                    assert_eq!(path.span.start, source.find('"').unwrap());
                    assert_eq!(path.span.end, path.span.start + head.len());
                }
            }
            if tail.starts_with(" as") {
                let alias = import.alias.as_ref().unwrap();
                assert_eq!(alias.text, "chosen");
                assert_eq!(alias.span.start, source.find("chosen").unwrap());
                assert!(import.selection.is_none());
            } else {
                assert!(import.alias.is_none());
            }
            if tail.starts_with("::") {
                let selection = import.selection.as_ref().unwrap();
                assert_eq!(&source[selection.span.start..selection.span.end], tail);
                assert_eq!(selection.span.start, source.find("::").unwrap());
                match &selection.kind {
                    Imports::All { .. } => assert_eq!(tail, "::*"),
                    Imports::Names(names) => {
                        let expected = if tail == "::value" {
                            vec!["value"]
                        } else {
                            vec!["first", "second"]
                        };
                        assert_eq!(
                            names
                                .iter()
                                .map(|name| name.text.as_str())
                                .collect::<Vec<_>>(),
                            expected
                        );
                    }
                }
            } else {
                assert!(import.selection.is_none());
            }
        }
    }
}

#[test]
fn single_and_braced_selectors_normalize_alike_without_erasing_spelling() {
    for selector in ["::value", "::{value}", ":: { value }"] {
        let source = format!("use std{selector}");
        let (import, _) = import(&source);
        let selection = import.selection.unwrap();
        assert_eq!(&source[selection.span.start..selection.span.end], selector);
        let Imports::Names(names) = selection.kind else {
            panic!("expected names");
        };
        assert_eq!(names.len(), 1);
        assert_eq!(names[0].text, "value");
    }
    let (plain, _) = import("use std");
    let (all, _) = import("use std::*");
    assert_eq!(plain.selection, None);
    assert!(matches!(
        all.selection,
        Some(ImportSelection {
            kind: Imports::All { .. },
            ..
        })
    ));
}

#[test]
fn quoted_paths_decode_only_the_adopted_escape_rules() {
    for (raw, decoded) in [
        (r#""line\nbreak.cart""#, "line\nbreak.cart"),
        (r#""tab\tname.cart""#, "tab\tname.cart"),
        (r#""quote\"slash\\.cart""#, "quote\"slash\\.cart"),
        (r#""unknown\r\u0041\q\λ.cart""#, "unknownru0041qλ.cart"),
        (r#""""#, ""),
    ] {
        let source = format!("# λ\nuse {raw}");
        let (import, _) = import(&source);
        let UseSource::File(path) = import.source else {
            panic!("expected file path");
        };
        assert_eq!(path.raw, raw);
        assert_eq!(path.decoded, decoded);
        assert_eq!(
            path.span,
            Span {
                start: source.find('"').unwrap(),
                end: source.len()
            }
        );
    }
}

#[test]
fn qualified_values_and_calls_preserve_segments_and_offsets() {
    let source = "# λ\nx = ns :: inner::value\ny = ns::inner::function(1, local)\n";
    let document = ast::parse_document(source).unwrap();
    for item in &document.items {
        let ItemKind::Binding(binding) = &item.kind else {
            panic!("expected binding");
        };
        assert_expr_spans(source, &binding.value);
    }
    let ItemKind::Binding(value) = &document.items[0].kind else {
        panic!();
    };
    let ExprKind::QualifiedName(name) = &value.value.kind else {
        panic!();
    };
    assert_eq!(name.namespace.text, "ns");
    assert_eq!(
        name.members
            .iter()
            .map(|member| member.text.as_str())
            .collect::<Vec<_>>(),
        ["inner", "value"]
    );
    assert_eq!(
        &source[name.span.start..name.span.end],
        "ns :: inner::value"
    );
    let ItemKind::Binding(call) = &document.items[1].kind else {
        panic!();
    };
    let ExprKind::Call {
        function: NameRef::Qualified(name),
        arguments,
    } = &call.value.kind
    else {
        panic!();
    };
    assert_eq!(name.namespace.text, "ns");
    assert_eq!(name.members[1].text, "function");
    assert_eq!(
        &source[name.span.start..name.span.end],
        "ns::inner::function"
    );
    assert_eq!(arguments.len(), 2);
    assert!(
        matches!(expression("f(1)").kind, ExprKind::Call { function: NameRef::Local(Name { text, .. }), .. } if text == "f")
    );
}

#[test]
fn import_alias_and_selection_are_a_typed_source_form_refusal() {
    for head in ["std", "\"λ.cart\""] {
        for selector in ["::*", "::name", "::{one, two}"] {
            let source = format!("# λ\nuse {head}{selector} as alias");
            assert!(!cartan_syntax::parse_document(&source).has_errors());
            assert_eq!(
                ast::parse_document(&source).unwrap_err(),
                vec![Error::Form(FormDiagnostic {
                    kind: FormDiagnosticKind::UseAliasAndImports,
                    span: Span {
                        start: source.find("use").unwrap(),
                        end: source.len()
                    },
                })]
            );
        }
    }
}

#[test]
fn import_extension_keeps_unsupported_clauses_and_grammar_failures_structured() {
    for source in [
        "use std with (x: 1)",
        "use \"file.cart\" as file with (x: 1)",
        "x = ns::f'(1)",
    ] {
        assert!(
            !cartan_syntax::parse_document(source).has_errors(),
            "{source}"
        );
        let errors = ast::parse_document(source).unwrap_err();
        assert!(errors.iter().all(|error| matches!(
            error,
            Error::Form(FormDiagnostic {
                kind: FormDiagnosticKind::UnsupportedConstruct { .. },
                ..
            })
        )));
        for error in errors {
            assert!(source.get(error.span().start..error.span().end).is_some());
        }
    }
    for source in [
        "ns::f(x) = x",
        "use",
        "use \"unfinished",
        "use std::",
        "use std as",
        "use std::{",
    ] {
        let cst = cartan_syntax::parse_document(source);
        assert!(cst.has_errors(), "{source}");
        assert_eq!(
            ast::parse_document(source).unwrap_err(),
            cst.diagnostics
                .into_iter()
                .map(Error::Grammar)
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn named_maps_preserve_empty_nested_duplicate_entries_and_utf8_spans() {
    assert!(matches!(expression("{}").kind, ExprKind::Map(entries) if entries.is_empty()));
    let source = "{# λ\n a: 1, a: {b: value}, other: xs[0]}";
    let expr = expression(source);
    assert_eq!(&source[expr.span.start..expr.span.end], source);
    let ExprKind::Map(entries) = expr.kind else {
        panic!()
    };
    assert_eq!(entries.len(), 3);
    let MapKey::Static(first) = &entries[0].key else {
        panic!()
    };
    let MapKey::Static(second) = &entries[1].key else {
        panic!()
    };
    assert_eq!(first.text, "a");
    assert_eq!(second.text, "a");
    assert_ne!(first.span, second.span);
    assert_eq!(
        &source[entries[1].span.start..entries[1].span.end],
        "a: {b: value}"
    );
    assert!(matches!(entries[1].value.kind, ExprKind::Map(_)));
    assert!(matches!(entries[2].value.kind, ExprKind::Index { .. }));
    assert!(matches!(expression("{value}").kind, ExprKind::Body(_)));
}

#[test]
fn brace_pattern_locals_keep_nested_struct_and_discard_readings() {
    // Unchanged source forms used by graph's Struct-pattern consumer.
    let structs = "flag = false\n\
        t = for [i] in [0..4 periodic] { 1.0 }\n\
        s = {x: 1.0, n: 2, w: t[1], inner: {scale: 3.0}}\n\
        other = {x: 5.0, n: 6, w: t[2], inner: {scale: 7.0}}\n";
    for tail in [
        "y = {\n    { x, n: k, inner: { scale } } := s\n    x * k + scale\n}",
        "y = {\n    { x, w: _ } := s\n    x\n}",
        "y = {\n    { w } := s\n    w\n}",
        "c = if flag { s } else { other }\ny = {\n    { x } := c\n    x\n}",
        "f({ n }) = n * 2\ny = f(s)",
    ] {
        let source = format!("{structs}{tail}");
        let document =
            ast::parse_document(&source).unwrap_or_else(|errors| panic!("{source}: {errors:?}"));
        let ItemKind::Binding(binding) = &document.items.last().unwrap().kind else {
            panic!()
        };
        assert_expr_spans(&source, &binding.value);
    }
}

#[test]
fn nested_value_bodies_do_not_commit_speculative_type_errors() {
    let source = "v = 1\nx = {a: {v}}";
    let document = ast::parse_document(source).unwrap();
    let ItemKind::Binding(binding) = &document.items[1].kind else {
        panic!()
    };
    assert_expr_spans(source, &binding.value);
    let ExprKind::Map(entries) = &binding.value.kind else {
        panic!()
    };
    assert!(matches!(entries[0].value.kind, ExprKind::Body(_)));

    // The generic case must not mistake a value prefix ending before `>` for
    // a complete entry. The first local also exercises a discarded value error.
    for source in [
        "x = {t: [Int; 2] := values\n y: {field} := value\n y}",
        "x = {t: [Int; 2] := values\n y: Map<{field}> := value\n y}",
    ] {
        // the bare member is a struct entry that states no kind
        let errors = ast::parse_document(source).unwrap_err();
        let [Error::Form(FormDiagnostic {
            kind: FormDiagnosticKind::UntypedEntry,
            span,
        })] = errors.as_slice()
        else {
            panic!("{errors:?}")
        };
        let field = source.find("field").unwrap();
        assert_eq!(
            *span,
            Span {
                start: field,
                end: field + "field".len()
            }
        );
    }
}

#[test]
fn mixed_map_entries_retain_key_forms_source_order_and_utf8_spans() {
    let source = "{# λ\n name: 1, k => value, \"name\" => {nested: \"λ\"}, name: 3}";
    let expr = expression(source);
    assert_expr_spans(source, &expr);
    assert_eq!(&source[expr.span.start..expr.span.end], source);
    let ExprKind::Map(entries) = &expr.kind else {
        panic!("{expr:?}")
    };
    assert_eq!(entries.len(), 4);
    assert!(matches!(&entries[0].key, MapKey::Static(name) if name.text == "name"));
    assert!(
        matches!(&entries[1].key, MapKey::Computed(Expr {kind: ExprKind::Name(name), ..}) if name.text == "k")
    );
    // A constant String key remains computed, even beside the same static name.
    assert!(
        matches!(&entries[2].key, MapKey::Computed(Expr {kind: ExprKind::String(key), ..}) if key.value == "name")
    );
    assert!(matches!(&entries[3].key, MapKey::Static(name) if name.text == "name"));
    let written: Vec<_> = entries
        .iter()
        .map(|entry| &source[entry.span.start..entry.span.end])
        .collect();
    assert_eq!(
        written,
        [
            "name: 1",
            "k => value",
            "\"name\" => {nested: \"λ\"}",
            "name: 3"
        ]
    );
    assert!(matches!(entries[2].value.kind, ExprKind::Map(_)));
}

#[test]
fn computed_map_keys_keep_complete_expressions_and_separator_spans() {
    for key in [
        "key",
        "\"λ\"",
        "\"=>\"",
        "make(x)",
        "ns::make(x)",
        "xs[0]",
        "(key)",
        "left + right",
        "a >= b",
        "a == b",
        "if condition { \"a\" } else { \"b\" }",
        "key: settings",
        "key: {setting: 1}",
        "{a: 1}",
        "{a: 1, key => value}",
        "{local := key\n local}",
        "[1, 2]",
        "1",
    ] {
        let source = format!("{{{key}\n =>\n value}}");
        let expr = expression(&source);
        assert_expr_spans(&source, &expr);
        let ExprKind::Map(entries) = expr.kind else {
            panic!("{key}")
        };
        assert_eq!(entries.len(), 1);
        let MapKey::Computed(computed) = &entries[0].key else {
            panic!("{key}")
        };
        assert_eq!(&source[computed.span.start..computed.span.end], key);
        assert_eq!(
            &source[entries[0].separator_span.start..entries[0].separator_span.end],
            "=>"
        );
    }
    let source = "{name\n :\n value}";
    let expr = expression(source);
    assert_expr_spans(source, &expr);
    let ExprKind::Map(entries) = expr.kind else {
        panic!()
    };
    assert!(matches!(&entries[0].key, MapKey::Static(name) if name.text == "name"));
}

#[test]
fn malformed_computed_map_entries_return_grammar_diagnostics() {
    for source in [
        "{=> 1}",
        "{key =>}",
        "{key = > 1}",
        "{key => 1 => 2}",
        "{name: 1, key => 2",
    ] {
        let tree = cartan_syntax::parse_expression(source);
        assert!(tree.has_errors(), "{source}");
        assert_eq!(
            ast::parse_expression(source).unwrap_err(),
            tree.diagnostics
                .into_iter()
                .map(Error::Grammar)
                .collect::<Vec<_>>(),
            "{source}"
        );
    }
}

#[test]
fn map_join_keeps_operand_order_additive_precedence_and_token_spans() {
    let expr = expression("a <> b <> c + d * e");
    let ExprKind::Binary {
        operator: BinaryOperator::Add,
        left,
        right,
    } = expr.kind
    else {
        panic!()
    };
    let ExprKind::MapJoin {
        left: first,
        right: third,
        ..
    } = left.kind
    else {
        panic!()
    };
    assert!(matches!(first.kind, ExprKind::MapJoin { .. }));
    assert!(matches!(third.kind, ExprKind::Name(Name { text, .. }) if text == "c"));
    assert!(matches!(
        right.kind,
        ExprKind::Binary {
            operator: BinaryOperator::Multiply,
            ..
        }
    ));
    let source = "{a:1}\n  <> {b:2}";
    let ExprKind::MapJoin { operator_span, .. } = expression(source).kind else {
        panic!()
    };
    assert_eq!(operator_span.start, source.find("<>").unwrap());
}

/// The two operands of a merge, which the expression must be.
fn merge(expr: Expr) -> (Expr, Expr) {
    let ExprKind::Merge { left, right, .. } = expr.kind else {
        panic!("{expr:?}")
    };
    (*left, *right)
}

fn is_name(expr: &Expr, expected: &str) -> bool {
    matches!(&expr.kind, ExprKind::Name(Name { text, .. }) if text == expected)
}

#[test]
fn merge_is_the_loosest_operator_and_groups_left() {
    let (left, right) = merge(expression("a | b | c"));
    assert!(is_name(&right, "c"));
    let (first, second) = merge(left);
    assert!(is_name(&first, "a") && is_name(&second, "b"));

    // every other operator binds its operands first
    let (left, right) = merge(expression("u | e but (x: 1.0)"));
    assert!(is_name(&left, "u"));
    assert!(matches!(right.kind, ExprKind::Update { .. }));
    let (left, right) = merge(expression("a ?? b | c"));
    assert!(matches!(left.kind, ExprKind::Default { .. }));
    assert!(is_name(&right, "c"));
    let (left, right) = merge(expression("a <> b | c + d"));
    assert!(matches!(left.kind, ExprKind::MapJoin { .. }));
    assert!(matches!(
        right.kind,
        ExprKind::Binary {
            operator: BinaryOperator::Add,
            ..
        }
    ));
    let (left, right) = merge(expression("p or q | r and s"));
    assert!(matches!(
        left.kind,
        ExprKind::Binary {
            operator: BinaryOperator::Or,
            ..
        }
    ));
    assert!(matches!(
        right.kind,
        ExprKind::Binary {
            operator: BinaryOperator::And,
            ..
        }
    ));
    let (left, right) = merge(expression("0..n | m..k"));
    assert!(matches!(left.kind, ExprKind::Range { .. }));
    assert!(matches!(right.kind, ExprKind::Range { .. }));
    let (left, right) = merge(expression("..0..n | x"));
    assert!(matches!(left.kind, ExprKind::Periodic(_)));
    assert!(is_name(&right, "x"));
    let (left, right) = merge(expression("not a | -b"));
    assert!(matches!(
        left.kind,
        ExprKind::Unary {
            operator: UnaryOperator::Not,
            ..
        }
    ));
    assert!(matches!(
        right.kind,
        ExprKind::Unary {
            operator: UnaryOperator::Negate,
            ..
        }
    ));
    let (_, right) = merge(expression("a | fn(x) { x }"));
    assert!(matches!(right.kind, ExprKind::Function { .. }));
    let (left, _) = merge(expression("if c { a } else { b } | m"));
    assert!(matches!(left.kind, ExprKind::If { .. }));
}

#[test]
fn merge_continues_a_line_and_keeps_its_token_span() {
    for source in ["a\n  | b", "a |\n  b", "a\n\n  |\n  b"] {
        let ExprKind::Merge {
            left,
            right,
            operator_span,
        } = expression(source).kind
        else {
            panic!("{source:?}")
        };
        assert!(is_name(&left, "a") && is_name(&right, "b"));
        assert_eq!(operator_span.start, source.find('|').unwrap());
        assert_eq!(operator_span.end, operator_span.start + 1);
    }

    // an item, a local and an entry each continue onto a line a bar opens
    let document = ast::parse_document("m = a\n  | b\nn = {\n  u := c\n    | d\n  u\n}\n").unwrap();
    let [first, second] = document.items.as_slice() else {
        panic!("{:?}", document.items)
    };
    let (ItemKind::Binding(first), ItemKind::Binding(second)) = (&first.kind, &second.kind) else {
        panic!("{:?}", document.items)
    };
    assert!(matches!(first.value.kind, ExprKind::Merge { .. }));
    let ExprKind::Body(body) = &second.value.kind else {
        panic!("{:?}", second.value)
    };
    let [BodyItem::Local(local), BodyItem::Result(_)] = body.items.as_slice() else {
        panic!("{:?}", body.items)
    };
    assert!(matches!(local.value.kind, ExprKind::Merge { .. }));
}

#[test]
fn merge_stands_wherever_an_expression_does() {
    // grouping parens, and a product's component in either position
    let (left, right) = merge(expression("(a | b) | c"));
    assert!(matches!(left.kind, ExprKind::Merge { .. }) && is_name(&right, "c"));
    for (source, merged) in [("(x: a | b, y: c)", 0), ("(x: a, y: b | c)", 1)] {
        let ExprKind::Product(entries) = expression(source).kind else {
            panic!("{source:?}")
        };
        assert_eq!(entries.len(), 2, "{source}");
        for (index, entry) in entries.iter().enumerate() {
            assert_eq!(
                matches!(entry.value.kind, ExprKind::Merge { .. }),
                index == merged,
                "{source}"
            );
        }
    }
    let ExprKind::Product(entries) = expression("(x: a | b)").kind else {
        panic!()
    };
    assert!(matches!(entries[0].value.kind, ExprKind::Merge { .. }));

    // a brace entry, an argument, a List item and a header
    let ExprKind::Map(entries) = expression("{ a: m | n | o, b: 2 }").kind else {
        panic!()
    };
    assert!(matches!(entries[0].value.kind, ExprKind::Merge { .. }));
    let ExprKind::Call { arguments, .. } = expression("f(a | b, c)").kind else {
        panic!()
    };
    assert!(matches!(arguments[0].kind, ExprKind::Merge { .. }));
    let ExprKind::List(items) = expression("[a | b, c]").kind else {
        panic!()
    };
    assert!(matches!(items[0].kind, ExprKind::Merge { .. }));
    let ExprKind::For(comprehension) = expression("for i in a | b { i }").kind else {
        panic!()
    };
    assert!(matches!(
        comprehension.collection.kind,
        ExprKind::Merge { .. }
    ));

    // the operands the collections record writes
    let (left, right) = merge(expression("prim | (tracer: 0.0)"));
    assert!(is_name(&left, "prim"));
    assert!(matches!(right.kind, ExprKind::Product(_)));
    let (left, right) = merge(expression("{a: 1} | each k in ks { {k => 2.5} }"));
    assert!(matches!(left.kind, ExprKind::Map(_)));
    assert!(matches!(right.kind, ExprKind::Each(_)));
}

#[test]
fn a_parenthesized_expression_is_applied_when_arguments_follow_it_at_once() {
    // the owner's example: a choice between two functions, applied
    let source = "(if n > 0 { f } else { g })(x)";
    let expr = expression(source);
    assert_eq!(expr.span.end, source.len());
    let ExprKind::Apply {
        function,
        arguments,
    } = expr.kind
    else {
        panic!("{expr:?}")
    };
    let ExprKind::If {
        consequence,
        alternative,
        ..
    } = &function.kind
    else {
        panic!("{function:?}")
    };
    assert!(is_name(consequence, "f"));
    assert!(is_name(alternative.as_deref().unwrap(), "g"));
    let [argument] = arguments.as_slice() else {
        panic!()
    };
    assert!(is_name(argument, "x"));

    // a name in parentheses, several arguments and none
    for (source, count) in [("(f)(x)", 1), ("(f)(x, y, 2.0)", 3), ("(f)()", 0)] {
        let ExprKind::Apply {
            function,
            arguments,
        } = expression(source).kind
        else {
            panic!("{source}")
        };
        assert!(is_name(&function, "f"), "{source}");
        assert_eq!(arguments.len(), count, "{source}");
    }

    // the result is an ordinary operand, and the head may span lines
    let ExprKind::Binary { left, .. } = expression("(if c { f } else { g })(x) + 1.0").kind else {
        panic!()
    };
    assert!(matches!(left.kind, ExprKind::Apply { .. }));
    let ExprKind::Index { target, .. } = expression("(f)(x)[0]").kind else {
        panic!()
    };
    assert!(matches!(target.kind, ExprKind::Apply { .. }));
    assert!(matches!(
        expression("(\n    if c { f }\n    else { g }\n)(x)").kind,
        ExprKind::Apply { .. }
    ));

    // a call applied, which is how a factory's result is used at once, and
    // applications chained to the left
    let ExprKind::Apply {
        function,
        arguments,
    } = expression("scale(2.0)(x)").kind
    else {
        panic!()
    };
    assert!(matches!(function.kind, ExprKind::Call { .. }));
    assert!(is_name(&arguments[0], "x"));
    let ExprKind::Apply { function, .. } = expression("make(a)(b)(c)").kind else {
        panic!()
    };
    let ExprKind::Apply {
        function: inner, ..
    } = function.kind
    else {
        panic!()
    };
    assert!(matches!(inner.kind, ExprKind::Call { .. }));
    assert!(matches!(
        expression("(if c { f } else { g })(a)(b)").kind,
        ExprKind::Apply { .. }
    ));
    assert!(matches!(
        expression("lib::scale(2.0)(x)").kind,
        ExprKind::Apply { .. }
    ));
    // an indexed value and a product are not applied
    assert!(ast::parse_document("y = u[0](x)\n").is_err());
    assert!(ast::parse_document("y = (a: 1.0)(x)\n").is_err());

    // a named call stays a call, and a description in head position stays
    // a constructor
    assert!(matches!(expression("f(x)").kind, ExprKind::Call { .. }));
    assert!(matches!(
        expression("(A | B)(B)").kind,
        ExprKind::Construct { .. }
    ));

    // the argument paren is immediate: with a space these are two values,
    // which nothing joins
    assert!(ast::parse_document("y = (f) (x)\n").is_err());
    // parentheses alone are still grouping
    assert!(is_name(&expression("(f)"), "f"));
}

#[test]
fn a_bar_without_two_operands_is_refused() {
    for source in ["| a", "a |", "a || b", "a | | b"] {
        assert!(ast::parse_expression(source).is_err(), "{source}");
    }
}

#[test]
fn configurable_constructor_preserves_atoms_body_order_and_braces() {
    let source = ":base\n :{a: 1} :over {\n value := a + 1\n value\n tail := 2\n}";
    let expr = expression(source);
    assert_eq!(
        expr.span,
        Span {
            start: 0,
            end: source.len()
        }
    );
    let ExprKind::Configurable { settings, body } = expr.kind else {
        panic!()
    };
    assert_eq!(settings.len(), 3);
    assert!(matches!(&settings[0].value.kind, ExprKind::Name(name) if name.text == "base"));
    assert!(matches!(settings[1].value.kind, ExprKind::Map(_)));
    assert!(matches!(&settings[2].value.kind, ExprKind::Name(name) if name.text == "over"));
    assert_eq!(
        &source[body.span.start..body.span.end],
        "{\n value := a + 1\n value\n tail := 2\n}"
    );
    assert!(matches!(
        &body.items[..],
        [BodyItem::Local(_), BodyItem::Result(_), BodyItem::Local(_)]
    ));
    for source in [
        ":{} {1}",
        ":(base <> over) {c}",
        ":ns::settings {c}",
        ":choose(x) {c}",
        ":settings[i] {c}",
        ":{c:1} {:other {c}}",
    ] {
        assert!(
            matches!(expression(source).kind, ExprKind::Configurable { .. }),
            "{source}"
        );
    }
    let source = "base = {c: 1}\nf(x) = :base :{d: 2} {local := x + c\n local + d}\nvalue = f(3):{c: 4}.{d: live}";
    let document = ast::parse_document(source).unwrap();
    assert_eq!(document.items.len(), 3);
    let ItemKind::Function(function) = &document.items[1].kind else {
        panic!()
    };
    assert!(matches!(function.body.kind, ExprKind::Configurable { .. }));
    assert_expr_spans(source, &function.body);
    let ItemKind::Binding(binding) = &document.items[2].kind else {
        panic!()
    };
    assert!(matches!(
        binding.value.kind,
        ExprKind::Configure {
            kind: ConfigureKind::Dot,
            ..
        }
    ));
    assert_expr_spans(source, &binding.value);
}

#[test]
fn configuration_chains_bind_left_and_keep_atom_call_index_and_dot_literal() {
    let source = "value :base :settings[i].{a: live} :next";
    let ExprKind::Configure {
        kind: ConfigureKind::Colon,
        target,
        settings,
        ..
    } = expression(source).kind
    else {
        panic!()
    };
    assert!(matches!(settings.kind, ExprKind::Name(name) if name.text == "next"));
    let ExprKind::Configure {
        kind: ConfigureKind::Dot,
        target,
        settings,
        ..
    } = target.kind
    else {
        panic!()
    };
    assert!(matches!(settings.kind, ExprKind::Map(_)));
    let ExprKind::Configure {
        kind: ConfigureKind::Colon,
        target,
        settings,
        ..
    } = target.kind
    else {
        panic!()
    };
    assert!(matches!(settings.kind, ExprKind::Index { .. }));
    assert!(matches!(
        target.kind,
        ExprKind::Configure {
            kind: ConfigureKind::Colon,
            ..
        }
    ));
    for source in [
        "value:make(x)",
        "value:ns::settings",
        "value:(base<>over)",
        "value.{}",
        "(:{c:1}{c}):{c:2}.{c:live}",
        "value\n .{a:1}\n :next",
    ] {
        assert!(
            matches!(expression(source).kind, ExprKind::Configure { .. }),
            "{source}"
        );
    }
    let ExprKind::Binary {
        operator: BinaryOperator::Add,
        right,
        ..
    } = expression("a + value:settings").kind
    else {
        panic!()
    };
    assert!(matches!(right.kind, ExprKind::Configure { .. }));
}

#[test]
fn configurable_forms_preserve_supported_values_and_reject_malformed_ones() {
    // Scope, types and configurable settings are graph decisions, not syntax checks.
    expression(":{x: (:base {y}), y: if flag { a } else { b }} {missing}");
    for source in [":base {}", ":base {1,2}"] {
        let errors = ast::parse_expression(source).unwrap_err();
        assert!(
            matches!(
                &errors[..],
                [Error::Form(FormDiagnostic {
                    kind: FormDiagnosticKind::BodyResultCount { .. },
                    ..
                })]
            ),
            "{source}: {errors:?}"
        );
    }
    for source in [
        ":",
        ":base",
        "value.",
        "value.(settings)",
        "value.name",
        ":base {x := 1",
    ] {
        let tree = cartan_syntax::parse_expression(source);
        assert!(tree.has_errors(), "{source}");
        let errors = ast::parse_expression(source).unwrap_err();
        assert_eq!(
            errors,
            tree.diagnostics
                .into_iter()
                .map(Error::Grammar)
                .collect::<Vec<_>>(),
            "{source}"
        );
    }
}

fn template(source: &str) -> Template {
    match expression(source).kind {
        ExprKind::Template(template) => template,
        kind => panic!("{source:?}: {kind:?}"),
    }
}

fn text(piece: &Piece) -> &str {
    match piece {
        Piece::Text(text) => &text.value,
        Piece::Hole(hole) => panic!("expected text, found {hole:?}"),
    }
}

fn hole(piece: &Piece) -> &Hole {
    match piece {
        Piece::Hole(hole) => hole,
        Piece::Text(text) => panic!("expected a hole, found {text:?}"),
    }
}

#[test]
fn strings_keep_raw_spelling_beside_decoded_unicode_text() {
    let source = r#""λ \"🐈\" \n\t\\ \x {x}""#;
    let ExprKind::String(string) = expression(source).kind else {
        panic!("{source}");
    };
    assert_eq!(string.form, StringForm::Quoted);
    assert_eq!(string.raw, source);
    assert_eq!(string.value, "λ \"🐈\" \n\t\\ x {x}");
    let source = "\"\"\"\n    λ \\n \"so\"\n      {x}\n    \"\"\"";
    let ExprKind::String(string) = expression(source).kind else {
        panic!("{source}");
    };
    assert_eq!(string.form, StringForm::Triple);
    assert_eq!(string.value, "λ \\n \"so\"\n  {x}\n");
    let ExprKind::String(empty) = expression("\"\"").kind else {
        panic!("empty");
    };
    assert_eq!(empty.value, "");
    // A string value is not an import path, and a binding's value can be a string.
    let document = ast::parse_document("x = \"a\"\ny = \"\"\"\n  b\n  \"\"\"\n").unwrap();
    for item in &document.items {
        let ItemKind::Binding(binding) = &item.kind else {
            panic!("{item:?}");
        };
        assert!(matches!(binding.value.kind, ExprKind::String(_)));
    }
}

#[test]
fn templates_merge_text_and_keep_ordinary_hole_expressions() {
    let template_ = template("f\"x = {x:.2} and {{literal}} {a + f(b)}\"");
    assert_eq!(template_.form, StringForm::Quoted);
    assert_eq!(template_.pieces.len(), 4);
    assert_eq!(text(&template_.pieces[0]), "x = ");
    let first = hole(&template_.pieces[1]);
    assert!(matches!(&first.expr.kind, ExprKind::Name(name) if name.text == "x"));
    let format = first.format.as_ref().unwrap();
    assert_eq!(format.raw, ".2");
    assert_eq!(format.precision.as_ref().map(|p| p.digits), Some(2));
    assert_eq!(format.notation, None);
    // Escapes and chunks between holes form one piece with written spelling.
    let Piece::Text(middle) = &template_.pieces[2] else {
        panic!();
    };
    assert_eq!(middle.value, " and {literal} ");
    assert_eq!(middle.raw, " and {{literal}} ");
    let last = hole(&template_.pieces[3]);
    assert!(last.format.is_none());
    assert!(matches!(
        last.expr.kind,
        ExprKind::Binary {
            operator: BinaryOperator::Add,
            ..
        }
    ));
    // Empty, hole-only and adjacent holes produce no empty text pieces.
    assert!(template("f\"\"").pieces.is_empty());
    let adjacent = template("f\"{a}{b}\"");
    assert_eq!(adjacent.pieces.len(), 2);
    assert!(adjacent
        .pieces
        .iter()
        .all(|piece| matches!(piece, Piece::Hole(_))));
    assert_eq!(template("f\"plain\"").pieces.len(), 1);
    // Quoted escapes decode; untagged braces are literal text.
    assert_eq!(text(&template("f\"a\\n\\\"b\\{\"").pieces[0]), "a\n\"b{");
    // Nested templates and strings are ordinary hole expressions.
    let nested = template("f\"<{f\"{x}\"}|{\"s\"}>\"");
    assert!(matches!(
        hole(&nested.pieces[1]).expr.kind,
        ExprKind::Template(_)
    ));
    assert!(matches!(
        hole(&nested.pieces[3]).expr.kind,
        ExprKind::String(_)
    ));
}

#[test]
fn template_spans_are_utf8_byte_offsets() {
    let source = "f\"λ🐈 {e:.3sci} ü\"";
    let template_ = template(source);
    let Piece::Text(first) = &template_.pieces[0] else {
        panic!();
    };
    assert_eq!(&source[first.span.start..first.span.end], "λ🐈 ");
    let hole_ = hole(&template_.pieces[1]);
    assert_eq!(&source[hole_.span.start..hole_.span.end], "{e:.3sci}");
    let format = hole_.format.as_ref().unwrap();
    assert_eq!(&source[format.span.start..format.span.end], ":.3sci");
    let precision = format.precision.as_ref().unwrap();
    assert_eq!(&source[precision.span.start..precision.span.end], ".3");
    assert_eq!(
        (precision.digits, format.notation),
        (3, Some(Notation::Sci))
    );
    assert_eq!(text(&template_.pieces[2]), " ü");
}

#[test]
fn raw_templates_dedent_across_holes_and_keep_backslashes() {
    let source = "f\"\"\"\n    x is {x}\n      \\n {y:eng}\n    \"\"\"";
    let template_ = template(source);
    assert_eq!(template_.form, StringForm::Triple);
    assert_eq!(text(&template_.pieces[0]), "x is ");
    assert_eq!(text(&template_.pieces[2]), "\n  \\n ");
    let format = hole(&template_.pieces[3]).format.as_ref().unwrap();
    assert_eq!(
        (format.precision.as_ref(), format.notation),
        (None, Some(Notation::Eng))
    );
    assert_eq!(text(&template_.pieces[4]), "\n");
    // Braces are still escaped by doubling in the raw form.
    assert_eq!(
        text(&template("f\"\"\"{{ \"q\" }}\"\"\"").pieces[0]),
        "{ \"q\" }"
    );
}

#[test]
fn malformed_formats_are_typed_form_errors_with_spans() {
    for (source, expected, written) in [
        ("f\"{1.0:log}\"", "notation", ":log"),
        ("f\"{1.0:.x}\"", "precision", ":."),
        ("f\"{1.0:.}\"", "precision", ":."),
        ("f\"{1.0:.99999999999}\"", "precision", ":.99999999999"),
        ("f\"{1.0:.3sc}\"", "notation", "sc"),
        ("f\"{1.0:3}\"", "notation", ":3"),
    ] {
        let errors = ast::parse_expression(source).unwrap_err();
        let [Error::Form(diagnostic)] = errors.as_slice() else {
            panic!("{source}: {errors:?}");
        };
        let found = &source[diagnostic.span.start..diagnostic.span.end];
        match (&diagnostic.kind, expected) {
            (FormDiagnosticKind::FormatPrecision { written: text }, "precision")
            | (FormDiagnosticKind::FormatNotation { written: text }, "notation") => {
                assert_eq!(found, text, "{source}");
                assert!(written.ends_with(found), "{source}: {found}");
            }
            (kind, _) => panic!("{source}: {kind:?}"),
        }
    }
}

#[test]
fn kind_declarations_keep_ordered_duplicate_entries_and_named_annotations() {
    let source = "kind P = {x: Real, n: Int, x: Vector<Real, 2>, q: Q}\np: P = {x: 1}\n";
    let document = ast::parse_document(source).unwrap();
    let ItemKind::Struct(declaration) = &document.items[0].kind else {
        panic!("{:?}", document.items[0]);
    };
    assert_name_span(source, &declaration.name);
    let names: Vec<_> = declaration
        .entries
        .iter()
        .map(|entry| entry.name.text.as_str())
        .collect();
    assert_eq!(names, ["x", "n", "x", "q"]);
    for entry in &declaration.entries {
        assert_name_span(source, &entry.name);
        assert!(source[entry.span.start..entry.span.end].starts_with(&entry.name.text));
    }
    assert!(matches!(
        &declaration.entries[2].annotation.kind,
        AnnotationKind::Apply { name: NameRef::Local(name), .. } if name.text == "Vector"
    ));
    let ItemKind::Binding(binding) = &document.items[1].kind else {
        panic!();
    };
    assert!(matches!(
        &binding.annotation.as_ref().unwrap().kind,
        AnnotationKind::Named(NameRef::Local(name)) if name.text == "P"
    ));
    assert!(matches!(binding.value.kind, ExprKind::Map(_)));
    // An inline struct may stand as an entry's type.
    let document = ast::parse_document("kind S = {p: {x: Real}}").unwrap();
    let ItemKind::Struct(declaration) = &document.items[0].kind else {
        panic!();
    };
    assert!(matches!(
        &declaration.entries[0].annotation.kind,
        AnnotationKind::Struct(entries) if entries.len() == 1 && entries[0].name.text == "x"
    ));
}

#[test]
fn raw_template_boundaries_survive_control_characters_beside_holes() {
    // Text runs are kept apart without any separator character, so text may contain U+0001.
    let source = "f\"\"\"\n  a\u{1}{x}\u{1}b\n  \u{1}{y}\n  \"\"\"";
    let template_ = template(source);
    assert_eq!(template_.pieces.len(), 5);
    assert_eq!(text(&template_.pieces[0]), "a\u{1}");
    assert!(
        matches!(&hole(&template_.pieces[1]).expr.kind, ExprKind::Name(name) if name.text == "x")
    );
    assert_eq!(text(&template_.pieces[2]), "\u{1}b\n\u{1}");
    assert!(
        matches!(&hole(&template_.pieces[3]).expr.kind, ExprKind::Name(name) if name.text == "y")
    );
    assert_eq!(text(&template_.pieces[4]), "\n");
    let ExprKind::String(string) = expression("\"\"\"\n  \u{1}x\n  \"\"\"").kind else {
        panic!();
    };
    assert_eq!(string.value, "\u{1}x\n");
}

#[test]
fn raw_templates_keep_backslashes_and_quotes_beside_holes_and_closers() {
    // A raw backslash before a hole, or before the closer, is text.
    let source = "f\"\"\"\\{n}\"\"\"";
    let template_ = template(source);
    let Piece::Text(slash) = &template_.pieces[0] else {
        panic!("{template_:?}");
    };
    assert_eq!((slash.value.as_str(), slash.raw.as_str()), ("\\", "\\"));
    assert_eq!(&source[slash.span.start..slash.span.end], "\\");
    let hole_ = hole(&template_.pieces[1]);
    assert_eq!(&source[hole_.span.start..hole_.span.end], "{n}");
    assert_eq!(template_.pieces.len(), 2);
    let trailing = template("f\"\"\"abc\\\"\"\"");
    assert_eq!(trailing.pieces.len(), 1);
    assert_eq!(text(&trailing.pieces[0]), "abc\\");
    // A quotation mark directly before a hole is text, not a closer.
    let source = "f\"\"\"\"{n}\"\"\"";
    let template_ = template(source);
    let Piece::Text(quote) = &template_.pieces[0] else {
        panic!("{template_:?}");
    };
    assert_eq!(quote.value, "\"");
    assert_eq!(&source[quote.span.start..quote.span.end], "\"");
    assert!(
        matches!(&hole(&template_.pieces[1]).expr.kind, ExprKind::Name(name) if name.text == "n")
    );
    // Quote runs merge with neighbouring chunks and doubled braces.
    let source = "f\"\"\"a\"\"{n}\"}}\"\"{{λ\"\"\"";
    let template_ = template(source);
    assert_eq!(template_.pieces.len(), 3);
    let Piece::Text(before) = &template_.pieces[0] else {
        panic!();
    };
    assert_eq!(before.value, "a\"\"");
    assert_eq!(&source[before.span.start..before.span.end], "a\"\"");
    let Piece::Text(after) = &template_.pieces[2] else {
        panic!();
    };
    assert_eq!(after.value, "\"}\"\"{λ");
    assert_eq!(after.raw, "\"}}\"\"{{λ");
    assert_eq!(&source[after.span.start..after.span.end], after.raw);
    // The quoted form keeps its backslash escapes, including before a brace.
    assert_eq!(text(&template("f\"a\\{\\\"\"").pieces[0]), "a{\"");
}

#[test]
fn a_function_expression_retains_equation_parameters_and_its_braced_body() {
    let source = "fn(x: Real, f: Real -> Real, _, [a, b]) { y := f(x)\n y * a }";
    let expression = expression(source);
    assert_eq!(
        expression.span,
        Span {
            start: 0,
            end: source.len()
        }
    );
    let ExprKind::Function { parameters, body } = expression.kind else {
        panic!("expected function expression");
    };
    // Equal-length heads keep every parameter's original span comparable.
    let equation = function(&source.replacen("fn", "ff", 1).replacen(") {", ") = {", 1));
    assert_eq!(parameters, equation.parameters);
    assert_eq!(
        &source[body.span.start..body.span.end],
        "{ y := f(x)\n y * a }"
    );
    assert!(matches!(body.kind, ExprKind::Body(Body { items, .. })
        if matches!(items.as_slice(), [BodyItem::Local(_), BodyItem::Result(_)])));
}

#[test]
fn malformed_function_expressions_are_refused() {
    // a literal is applied only in parentheses, `(fn(x) { x })(1)`
    for source in ["fn", "fn(x:)", "fn(x) x", "fn(x) { x", "fn(x) { x }(1)"] {
        let errors = ast::parse_expression(source).unwrap_err();
        assert!(
            matches!(errors.as_slice(), [Error::Grammar(_), ..]),
            "{source}: {errors:?}"
        );
    }
    for (source, count) in [("fn() {}", 0), ("fn(x) { 1\n2 }", 2)] {
        assert!(
            matches!(ast::parse_expression(source).unwrap_err().as_slice(),
            [Error::Form(FormDiagnostic { kind: FormDiagnosticKind::BodyResultCount { found }, .. })] if *found == count)
        );
    }
    assert!(matches!(expression("fnx").kind, ExprKind::Name(_)));
    assert!(ast::parse_document("fn = 1").is_err());
}

fn function(source: &str) -> Function {
    let document = ast::parse_document(source).unwrap_or_else(|errors| panic!("{errors:?}"));
    let Some(ItemKind::Function(function)) =
        document.items.into_iter().map(|item| item.kind).next_back()
    else {
        panic!("{source}");
    };
    function
}

fn signature(parameter: &Parameter) -> &Signature {
    match &parameter.annotation {
        Some(ParameterAnnotation::Signature(signature)) => signature,
        other => panic!("expected a signature, found {other:?}"),
    }
}

fn named(annotation: &Annotation) -> &str {
    match &annotation.kind {
        AnnotationKind::Named(NameRef::Local(name)) => &name.text,
        kind => panic!("expected a named type, found {kind:?}"),
    }
}

#[test]
fn signature_parameters_keep_ordered_slots_result_and_spans() {
    let source = "call_something(g: (Real, Real) -> Real, x: Real) = { g(1.0, x) }\n";
    let function_ = function(source);
    let text = |span: Span| &source[span.start..span.end];
    let g = &function_.parameters[0];
    assert_eq!(text(g.span), "g: (Real, Real) -> Real");
    let signature_ = signature(g);
    assert_eq!(text(signature_.span), "(Real, Real) -> Real");
    assert_eq!(text(signature_.arrow_span), "->");
    let arguments: Vec<_> = signature_.arguments.iter().map(named).collect();
    assert_eq!(arguments, ["Real", "Real"]);
    assert_eq!(text(signature_.arguments[1].span), "Real");
    assert!(signature_.arguments[1].span.start > signature_.arguments[0].span.end);
    assert_eq!(named(&signature_.result), "Real");
    assert!(signature_.result.span.start > signature_.arrow_span.end);
    // Ordinary value and unannotated parameters are unchanged.
    assert!(matches!(
        &function_.parameters[1].annotation,
        Some(ParameterAnnotation::Value(annotation)) if named(annotation) == "Real"
    ));
    assert!(function("f(x) = x").parameters[0].annotation.is_none());
    // Zero and one argument slots keep their parentheses.
    let zero = function("f(g: () -> Real) = g()");
    assert!(signature(&zero.parameters[0]).arguments.is_empty());
    let one = function("f(g: (Int) -> Real, h: (Real, Int, Real) -> Int) = 1");
    assert_eq!(signature(&one.parameters[0]).arguments.len(), 1);
    assert_eq!(signature(&one.parameters[1]).arguments.len(), 3);
    assert_eq!(named(&signature(&one.parameters[1]).result), "Int");
}

#[test]
fn signature_slots_take_generic_annotations_at_utf8_offsets() {
    let source = "label = \"λ 🐈\"\nf(g: (Array<Real, 1>, Vector<Real, 2>) -> Mat<3, 3>) = 1\n";
    let function_ = function(source);
    let signature_ = signature(&function_.parameters[0]);
    let text = |span: Span| &source[span.start..span.end];
    assert_eq!(
        text(signature_.span),
        "(Array<Real, 1>, Vector<Real, 2>) -> Mat<3, 3>"
    );
    assert_eq!(text(signature_.arguments[0].span), "Array<Real, 1>");
    assert_eq!(text(signature_.arguments[1].span), "Vector<Real, 2>");
    assert_eq!(text(signature_.result.span), "Mat<3, 3>");
    assert_eq!(text(signature_.arrow_span), "->");
    assert!(matches!(
        &signature_.arguments[0].kind,
        AnnotationKind::Apply { name: NameRef::Local(name), arguments } if name.text == "Array" && arguments.len() == 2
    ));
}

#[test]
fn signatures_outside_parameters_are_typed_by_position_at_the_arrow() {
    for (source, expected, written) in [
        (
            "x: (Real) -> Real = 1",
            SignaturePosition::Binding,
            "(Real) -> Real",
        ),
        (
            "param p: () -> Real = 1",
            SignaturePosition::Binding,
            "() -> Real",
        ),
        (
            "x = { c: (Real) -> Real := 2\n c }",
            SignaturePosition::Local,
            "(Real) -> Real",
        ),
        (
            "x: List<(Real) -> Real> = 1",
            SignaturePosition::TypeArgument,
            "(Real) -> Real",
        ),
        (
            "f(g: ((Real) -> Real, Real) -> Real) = 1",
            SignaturePosition::SignatureArgument,
            "(Real) -> Real",
        ),
        (
            "f(g: (Real) -> (Int) -> Real) = 1",
            SignaturePosition::SignatureResult,
            "(Int) -> Real",
        ),
    ] {
        let errors = ast::parse_document(source).unwrap_err();
        let [Error::Form(FormDiagnostic {
            kind:
                FormDiagnosticKind::SignatureOutsideParameter {
                    position,
                    signature_span,
                },
            span,
        })] = errors.as_slice()
        else {
            panic!("{source}: {errors:?}");
        };
        assert_eq!(*position, expected, "{source}");
        assert_eq!(&source[span.start..span.end], "->", "{source}");
        assert_eq!(
            &source[signature_span.start..signature_span.end],
            written,
            "{source}"
        );
    }
    // The unary spelling is equally refused outside a parameter.
    for (source, expected) in [
        ("x: Real -> Real = 1", SignaturePosition::Binding),
        ("x = { c: Real -> Real := 2\n c }", SignaturePosition::Local),
        (
            "f(g: Real -> Int -> Real) = 1",
            SignaturePosition::SignatureResult,
        ),
    ] {
        let errors = ast::parse_document(source).unwrap_err();
        let [Error::Form(FormDiagnostic {
            kind:
                FormDiagnosticKind::SignatureOutsideParameter {
                    position,
                    signature_span,
                },
            span,
        })] = errors.as_slice()
        else {
            panic!("{source}: {errors:?}");
        };
        assert_eq!(*position, expected, "{source}");
        assert_eq!(&source[span.start..span.end], "->");
        assert!(source[signature_span.start..signature_span.end].ends_with("Real"));
    }
    // A `kind` declaration names data, so a signature in its entry is
    // refused at the arrow, in either spelling; a `protocol` names one.
    for source in [
        "kind S = {p: (Real) -> Real}",
        "kind S = {a: Int, p: Real -> Real}",
    ] {
        let errors = ast::parse_document(source).unwrap_err();
        let [Error::Form(FormDiagnostic {
            kind: FormDiagnosticKind::SignatureOutsideParameter { position, .. },
            span,
        })] = errors.as_slice()
        else {
            panic!("{source}: {errors:?}");
        };
        assert_eq!(*position, SignaturePosition::KindDeclaration, "{source}");
        assert_eq!(&source[span.start..span.end], "->");
    }
    // A fiber's component takes a bare fiber type, so an arrow there stays a
    // structured grammar error.
    let source = "fiber F = (p: (Real) -> Real)";
    let errors = ast::parse_document(source).unwrap_err();
    assert!(
        errors
            .iter()
            .all(|error| matches!(error, Error::Grammar(_))),
        "{source}: {errors:?}"
    );
    // Namespace holes remain unsupported.
    let source = "namespace a() { f(g: (Real) -> Real) = 1 }";
    let errors = ast::parse_document(source).unwrap_err();
    assert!(
        errors.iter().all(|error| matches!(
            error,
            Error::Form(FormDiagnostic {
                kind: FormDiagnosticKind::UnsupportedConstruct { .. },
                ..
            })
        )),
        "{source}: {errors:?}"
    );
}

fn parameter_signature(source: &str) -> Signature {
    signature(&function(source).parameters[0]).clone()
}

fn without_spans(value: &impl std::fmt::Debug) -> String {
    // Debug text with every span removed, for comparing shapes only.
    let text = format!("{value:?}");
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find("span: Span {") {
        out.push_str(&rest[..at]);
        rest = &rest[at + rest[at..].find('}').unwrap() + 1..];
    }
    out + rest
}

#[test]
fn unary_signatures_match_parenthesized_ones_with_written_spans() {
    let source = "f(x: Real, g: Real -> {a: Real, b: Real}) = x";
    let function_ = function(source);
    let text = |span: Span| &source[span.start..span.end];
    let unary = signature(&function_.parameters[1]);
    assert_eq!(text(unary.span), "Real -> {a: Real, b: Real}");
    assert_eq!(text(unary.arrow_span), "->");
    assert_eq!(text(unary.arguments[0].span), "Real");
    assert_eq!(text(unary.result.span), "{a: Real, b: Real}");
    let AnnotationKind::Struct(entries) = &unary.result.kind else {
        panic!("{unary:?}");
    };
    let names: Vec<_> = entries
        .iter()
        .map(|entry| entry.name.text.as_str())
        .collect();
    assert_eq!(names, ["a", "b"]);
    // The unary and parenthesized spellings give the same shape.
    for (unary, parenthesized) in [
        ("f(g: Real -> Real) = 1", "f(g: (Real) -> Real) = 1"),
        (
            "f(g: Array<Real, 1> -> Int) = 1",
            "f(g: (Array<Real, 1>) -> Int) = 1",
        ),
        (
            "f(g: {a: Real} -> {b: Int}) = 1",
            "f(g: ({a: Real}) -> {b: Int}) = 1",
        ),
    ] {
        let (left, right) = (
            parameter_signature(unary),
            parameter_signature(parenthesized),
        );
        assert_eq!(left.arguments.len(), 1);
        assert_eq!(
            without_spans(&(&left.arguments, &left.result)),
            without_spans(&(&right.arguments, &right.result)),
            "{unary}"
        );
    }
    // A named signature formal stays out.
    let errors = ast::parse_document("f(g: (x: Real) -> Real) = 1").unwrap_err();
    assert!(
        matches!(
            errors.as_slice(),
            [Error::Form(FormDiagnostic {
                kind: FormDiagnosticKind::UnsupportedConstruct { kind: found },
                ..
            })] if found == "component"
        ),
        "{errors:?}"
    );
}

#[test]
fn inline_structs_nest_keep_order_duplicates_empty_forms_and_brace_spans() {
    let source = "label = \"λ\"\nf(x: {b: Int, a: {}, b: Array<{c: Real}, 1>}) = x\n";
    let document = ast::parse_document(source).unwrap();
    let ItemKind::Function(function_) = &document.items[1].kind else {
        panic!();
    };
    let Some(ParameterAnnotation::Value(annotation)) = &function_.parameters[0].annotation else {
        panic!();
    };
    let text = |span: Span| &source[span.start..span.end];
    assert_eq!(
        text(annotation.span),
        "{b: Int, a: {}, b: Array<{c: Real}, 1>}"
    );
    let AnnotationKind::Struct(entries) = &annotation.kind else {
        panic!();
    };
    let names: Vec<_> = entries
        .iter()
        .map(|entry| entry.name.text.as_str())
        .collect();
    assert_eq!(names, ["b", "a", "b"]);
    for entry in entries {
        assert_name_span(source, &entry.name);
        assert!(text(entry.span).starts_with(&entry.name.text));
    }
    assert!(
        matches!(&entries[1].annotation.kind, AnnotationKind::Struct(empty) if empty.is_empty())
    );
    assert_eq!(text(entries[1].annotation.span), "{}");
    let AnnotationKind::Apply { arguments, .. } = &entries[2].annotation.kind else {
        panic!();
    };
    let TypeArgument::Type(element) = &arguments[0] else {
        panic!();
    };
    assert_eq!(text(element.span), "{c: Real}");
    assert!(matches!(&element.kind, AnnotationKind::Struct(inner) if inner[0].name.text == "c"));
    // Bindings, locals, fiber components and generic arguments admit the form;
    // graph decides where a struct is semantically eligible.
    for source in [
        "x: {a: Real} = 1",
        "x = { c: {a: Real} := 2\n c }",
        "fiber F = (p: {x: Real})",
        "x: List<{a: Real}> = 1",
    ] {
        assert!(ast::parse_document(source).is_ok(), "{source}");
    }
}

fn key_text<'a>(source: &'a str, key: &ComponentKey) -> &'a str {
    let span = match key {
        ComponentKey::Name(name) => name.span,
        ComponentKey::Position(number) => number.span,
        ComponentKey::Pair { span, .. } => *span,
    };
    &source[span.start..span.end]
}

#[test]
fn component_reads_take_name_position_and_pair_keys_at_their_precedence() {
    for (source, key) in [
        ("rho of u", "rho"),
        ("0 of v", "0"),
        ("(0, 1) of m", "(0, 1)"),
    ] {
        let ExprKind::Projection { key: found, value } = expression(source).kind else {
            panic!("{source}");
        };
        assert_eq!(key_text(source, &found), key);
        assert!(matches!(value.kind, ExprKind::Name(_)), "{source}");
    }
    // `of` binds tighter than arithmetic and unary minus, looser than postfix.
    let ExprKind::Binary {
        operator: BinaryOperator::Add,
        left,
        ..
    } = expression("0 of v + 1").kind
    else {
        panic!();
    };
    assert!(matches!(left.kind, ExprKind::Projection { .. }));
    let ExprKind::Unary {
        operator: UnaryOperator::Negate,
        operand,
    } = expression("-0 of v").kind
    else {
        panic!();
    };
    assert!(matches!(operand.kind, ExprKind::Projection { .. }));
    for source in ["0 of v[s]", "0 of f(x)"] {
        let ExprKind::Projection { value, .. } = expression(source).kind else {
            panic!("{source}");
        };
        assert!(
            matches!(value.kind, ExprKind::Index { .. } | ExprKind::Call { .. }),
            "{source}"
        );
    }
    // Reads nest from the right.
    let ExprKind::Projection { key, value } = expression("a of b of c").kind else {
        panic!();
    };
    assert!(matches!(key, ComponentKey::Name(name) if name.text == "a"));
    assert!(matches!(value.kind, ExprKind::Projection { .. }));
    // A real spelling is kept for analysis to refuse; a pair needs two positions.
    let ExprKind::Projection {
        key: ComponentKey::Position(number),
        ..
    } = expression("1.5 of v").kind
    else {
        panic!();
    };
    assert_eq!(number.text, "1.5");
    let errors = ast::parse_expression("(0, 1, 2) of m").unwrap_err();
    assert!(matches!(
        errors.as_slice(),
        [Error::Form(FormDiagnostic { kind: FormDiagnosticKind::ComponentKeyPositions { found: 3 }, span })]
            if span.start == 0 && span.end == 9
    ));
}

#[test]
fn updates_take_partial_products_chain_left_and_bind_looser_than_reads() {
    let source = "u but (D: 9.0, 0: x, (0, 1): 1.0, D: 2.0)";
    let ExprKind::Update {
        base,
        overrides,
        operator_span,
    } = expression(source).kind
    else {
        panic!();
    };
    assert_eq!(&source[operator_span.start..operator_span.end], "but");
    assert!(matches!(base.kind, ExprKind::Name(name) if name.text == "u"));
    let ExprKind::Product(entries) = &overrides.kind else {
        panic!();
    };
    let keys: Vec<_> = entries
        .iter()
        .map(|entry| key_text(source, &entry.key))
        .collect();
    assert_eq!(keys, ["D", "0", "(0, 1)", "D"]);
    assert_eq!(
        &source[entries[2].span.start..entries[2].span.end],
        "(0, 1): 1.0"
    );
    // Updates group left, continue across a line, and bind looser than `of`.
    let ExprKind::Update { base, .. } = expression("u but (D: 9.0) but (S: 7.0)").kind else {
        panic!();
    };
    assert!(matches!(base.kind, ExprKind::Update { .. }));
    assert!(matches!(
        expression("u\n but (D: 1.0)").kind,
        ExprKind::Update { .. }
    ));
    let ExprKind::Update { base, .. } = expression("0 of v but (D: 1.0)").kind else {
        panic!();
    };
    assert!(matches!(base.kind, ExprKind::Projection { .. }));
    // Overrides are ordinary values, and nested partial products stay nested.
    for source in ["u but o", "u but f(x)", "u but (D: (x: 1.0))"] {
        assert!(
            matches!(expression(source).kind, ExprKind::Update { .. }),
            "{source}"
        );
    }
}

fn local_pattern(source: &str) -> Pattern {
    let ExprKind::Body(body) = expression(source).kind else {
        panic!("{source}");
    };
    let BodyItem::Local(local) = &body.items[0] else {
        panic!("{source}");
    };
    assert_pattern_spans(source, &local.pattern);
    local.pattern.clone()
}

#[test]
fn constructor_component_and_brace_patterns_nest_with_spans() {
    let source = "{ P(_, (k: a, 0: [b, c]), { rho, vel: (x: v) }) := m\n a }";
    let pattern = local_pattern(source);
    let text = |span: Span| &source[span.start..span.end];
    let PatternKind::Constructor { head, items } = &pattern.kind else {
        panic!("{pattern:?}");
    };
    assert_eq!(head.text, "P");
    assert_eq!(items.len(), 3);
    assert!(matches!(items[0].kind, PatternKind::Wildcard));
    let PatternKind::Components(components) = &items[1].kind else {
        panic!();
    };
    assert_eq!(text(items[1].span), "(k: a, 0: [b, c])");
    assert!(matches!(&components[0].key, ComponentKey::Name(name) if name.text == "k"));
    assert!(matches!(&components[1].key, ComponentKey::Position(number) if number.text == "0"));
    assert!(matches!(components[1].pattern.kind, PatternKind::List(_)));
    assert_eq!(text(components[1].span), "0: [b, c]");
    let PatternKind::Entries(entries) = &items[2].kind else {
        panic!();
    };
    assert_eq!(text(items[2].span), "{ rho, vel: (x: v) }");
    assert!(entries[0].pattern.is_none());
    assert_eq!(entries[0].key.text, "rho");
    assert!(matches!(
        entries[1].pattern.as_ref().map(|pattern| &pattern.kind),
        Some(PatternKind::Components(_))
    ));
    // Every admitted position takes the new forms.
    for source in [
        "{ rho } = m",
        "(k: a) = m",
        "f(P(a, b), { rho }, (k: c)) = a",
        "x = for { rho } in d { rho }",
        "x = for P(a, b) in d { a }",
        "x = reduce s := 0 for (k: a) in d { s + a }",
        "f((a, P(b, c)): F) = a",
    ] {
        assert!(ast::parse_document(source).is_ok(), "{source}");
    }
    // An inline description head is outside this subset.
    let errors = ast::parse_document("x = { (D: Real, E: Real)(d, e) := m\n d }").unwrap_err();
    assert!(matches!(
        errors.as_slice(),
        [Error::Form(FormDiagnostic { kind: FormDiagnosticKind::UnsupportedConstruct { kind }, .. })]
            if kind == "described_head"
    ));
}

#[test]
fn only_names_discards_and_positional_tuples_take_a_stated_type() {
    for (source, pattern, written) in [
        ("x = { [a, b]: T := m\n a }", "[a, b]", "T"),
        ("x = { { rho }: S := m\n rho }", "{ rho }", "S"),
        ("x = { P(a): Q := m\n a }", "P(a)", "Q"),
        ("f([a, b]: T) = a", "[a, b]", "T"),
    ] {
        let errors = ast::parse_document(source).unwrap_err();
        let [Error::Form(FormDiagnostic {
            kind: FormDiagnosticKind::PatternTypeAnnotation { pattern_span },
            span,
        })] = errors.as_slice()
        else {
            panic!("{source}: {errors:?}");
        };
        assert_eq!(
            &source[pattern_span.start..pattern_span.end],
            pattern,
            "{source}"
        );
        assert_eq!(&source[span.start..span.end], written, "{source}");
    }
    // A typed discard takes part in overload selection.
    for source in [
        "x = { a: Real := m\n a }",
        "f((a, b): F) = a",
        "x: Real = 1",
        "f(g: (Real) -> Real) = 1",
        "f(_: Real) = 1",
        "x = { _: Real := m\n 1 }",
    ] {
        assert!(ast::parse_document(source).is_ok(), "{source}");
    }
}

fn default_parts(expr: Expr) -> (Expr, Expr) {
    match expr.kind {
        ExprKind::Default {
            value, fallback, ..
        } => (*value, *fallback),
        kind => panic!("expected a default, found {kind:?}"),
    }
}

#[test]
fn presence_defaults_group_right_between_arithmetic_and_comparisons() {
    // Right-associative: `a ?? b ?? c` is `a ?? (b ?? c)`.
    let (value, fallback) = default_parts(expression("a ?? b ?? c"));
    assert!(matches!(value.kind, ExprKind::Name(_)));
    assert!(matches!(fallback.kind, ExprKind::Default { .. }));
    // Looser than arithmetic, tighter than comparisons and Boolean words.
    let (_, fallback) = default_parts(expression("m ?? n + 1"));
    assert!(matches!(
        fallback.kind,
        ExprKind::Binary {
            operator: BinaryOperator::Add,
            ..
        }
    ));
    for (source, operator) in [
        ("m ?? 0 > 3", BinaryOperator::Greater),
        ("a ?? b and c", BinaryOperator::And),
    ] {
        let ExprKind::Binary {
            operator: found,
            left,
            ..
        } = expression(source).kind
        else {
            panic!("{source}");
        };
        assert_eq!(found, operator, "{source}");
        assert!(matches!(left.kind, ExprKind::Default { .. }), "{source}");
    }
    let ExprKind::Binary { right, .. } = expression("a == b ?? c").kind else {
        panic!();
    };
    assert!(matches!(right.kind, ExprKind::Default { .. }));
    let ExprKind::Unary {
        operator: UnaryOperator::Not,
        operand,
    } = expression("not m ?? false").kind
    else {
        panic!();
    };
    assert!(matches!(operand.kind, ExprKind::Default { .. }));
    // A line beginning with `??` continues the expression; spans are exact.
    let source = "xs[i]\n  ?? 0.0";
    let expr = expression(source);
    let ExprKind::Default { operator_span, .. } = &expr.kind else {
        panic!();
    };
    assert_eq!(&source[operator_span.start..operator_span.end], "??");
    let (value, _) = default_parts(expression("(u ?? w)[i] ?? 0.0"));
    assert!(matches!(value.kind, ExprKind::Index { .. }));
}

#[test]
fn absence_comes_from_none_and_else_less_conditionals() {
    assert_eq!(expression("none").kind, ExprKind::None);
    let ExprKind::If { alternative, .. } = expression("if c { a }").kind else {
        panic!();
    };
    assert!(alternative.is_none());
}

#[test]
fn conditional_branches_are_braced_bodies() {
    // `else if` chains: the alternative is the inner conditional.
    let source = "if a { x } else if b { y } else { z }";
    let ExprKind::If {
        consequence,
        alternative: Some(alternative),
        ..
    } = expression(source).kind
    else {
        panic!();
    };
    assert_eq!(&source[consequence.span.start..consequence.span.end], "x");
    let ExprKind::If {
        alternative: Some(last),
        ..
    } = &alternative.kind
    else {
        panic!("{alternative:?}");
    };
    assert_eq!(
        &source[alternative.span.start..alternative.span.end],
        "if b { y } else { z }"
    );
    assert!(matches!(&last.kind, ExprKind::Name(name) if name.text == "z"));

    // A conditional nested in a branch keeps to its braces.
    let ExprKind::If {
        consequence,
        alternative: Some(_),
        ..
    } = expression("if a { if b { x } } else { y }").kind
    else {
        panic!();
    };
    assert!(matches!(
        consequence.kind,
        ExprKind::If {
            alternative: None,
            ..
        }
    ));

    // A branch holding locals is its body.
    let source = "if a { y := 2\n z := y + 1\n z } else { 0 }";
    let ExprKind::If { consequence, .. } = expression(source).kind else {
        panic!();
    };
    let ExprKind::Body(body) = &consequence.kind else {
        panic!("{consequence:?}");
    };
    assert!(matches!(
        body.items.as_slice(),
        [BodyItem::Local(_), BodyItem::Local(_), BodyItem::Result(_)]
    ));
    assert!(source[consequence.span.start..].starts_with('{'));

    // The braced conditional is a primary: the sum takes it whole.
    let ExprKind::Binary {
        operator: BinaryOperator::Add,
        left,
        ..
    } = expression("if c { a } else { b } + 1").kind
    else {
        panic!();
    };
    assert!(matches!(
        left.kind,
        ExprKind::If {
            alternative: Some(_),
            ..
        }
    ));

    // A branch takes no write, and exactly one result.
    let refused = |source: &str| {
        let errors = ast::parse_document(source).unwrap_err();
        let [Error::Form(FormDiagnostic { kind, .. })] = errors.as_slice() else {
            panic!("{source}: {errors:?}");
        };
        kind.clone()
    };
    assert!(matches!(
        refused("x = if c { u <- 1 }"),
        FormDiagnosticKind::UnsupportedConstruct { kind } if kind == "write"
    ));
    assert_eq!(
        refused("x = if c { 1 } else { }"),
        FormDiagnosticKind::BodyResultCount { found: 0 }
    );
}

#[test]
fn absence_marks_stand_at_each_lifting_position() {
    let text = |source: &str, expr: &Expr| source[expr.span.start..expr.span.end].to_owned();
    let lifted = |expr: &Expr| matches!(expr.kind, ExprKind::Lift { .. });
    let ExprKind::Call { arguments, .. } = expression("f(x?, y)").kind else {
        panic!();
    };
    assert!(lifted(&arguments[0]) && !lifted(&arguments[1]));
    let ExprKind::Index { target, .. } = expression("m?[0]").kind else {
        panic!();
    };
    assert!(lifted(&target));
    let ExprKind::Projection { value, .. } = expression("k of a?").kind else {
        panic!();
    };
    assert!(lifted(&value));
    let ExprKind::For(comprehension) = expression("for u in m? { u }").kind else {
        panic!();
    };
    assert!(lifted(&comprehension.collection));
    let ExprKind::For(comprehension) = expression("for [a, b] in [xs?, ys] { a }").kind else {
        panic!();
    };
    let ExprKind::List(collections) = &comprehension.collection.kind else {
        panic!();
    };
    assert!(lifted(&collections[0]) && !lifted(&collections[1]));
    let source = "{ p := g?\n p }";
    let ExprKind::Body(body) = expression(source).kind else {
        panic!();
    };
    let BodyItem::Local(local) = &body.items[0] else {
        panic!();
    };
    assert!(lifted(&local.value));
    assert_eq!(text(source, &local.value), "g?");
    // Whether a mark has an operation to lift through is analysis's check.
    assert!(matches!(expression("x? + 1").kind, ExprKind::Binary { .. }));
}

#[test]
fn optional_types_take_only_a_none_alternative() {
    for source in [
        "x: Real|None = 1",
        "x: List<Real|None> = 1",
        "state m: Real|None = none",
        "f(x: Real|None) = x",
        "f(g: Real|None -> Real) = 1",
        "f(g: (Real|None) -> Real|None) = 1",
    ] {
        let document =
            ast::parse_document(source).unwrap_or_else(|errors| panic!("{source}: {errors:?}"));
        let debug = format!("{document:?}");
        assert!(debug.contains("Optional"), "{source}");
    }
    let source = "x: Array<Real, 1>|None = 1";
    let document = ast::parse_document(source).unwrap();
    let ItemKind::Binding(binding) = &document.items[0].kind else {
        panic!();
    };
    let annotation = binding.annotation.as_ref().unwrap();
    assert_eq!(
        &source[annotation.span.start..annotation.span.end],
        "Array<Real, 1>|None"
    );
    let AnnotationKind::Optional { value, none_span } = &annotation.kind else {
        panic!();
    };
    assert_eq!(&source[none_span.start..none_span.end], "None");
    assert!(matches!(value.kind, AnnotationKind::Apply { .. }));
    // `T|None` is the only union.
    let source = "x: Real|Int = 1";
    let errors = ast::parse_document(source).unwrap_err();
    let [Error::Form(FormDiagnostic {
        kind: FormDiagnosticKind::UnionAlternative,
        span,
    })] = errors.as_slice()
    else {
        panic!("{errors:?}");
    };
    assert_eq!(&source[span.start..span.end], "Int");
}

fn roster(variants: &[Variant]) -> Vec<(&str, Option<&str>)> {
    variants
        .iter()
        .map(|variant| {
            let payload = variant.payload.as_ref().map(|payload| match &payload.kind {
                AnnotationKind::Named(NameRef::Local(name))
                | AnnotationKind::Apply {
                    name: NameRef::Local(name),
                    ..
                } => name.text.as_str(),
                AnnotationKind::Named(NameRef::Qualified(_))
                | AnnotationKind::Apply {
                    name: NameRef::Qualified(_),
                    ..
                } => "::",
                AnnotationKind::Struct(_) => "{}",
                AnnotationKind::Signature(_) => "->",
                AnnotationKind::Tuple(_) | AnnotationKind::TupleRepeat { .. } => "[]",
                AnnotationKind::Sum(_) => "|",
                AnnotationKind::SumKind(_) => "{|}",
                AnnotationKind::Product(_) => "()",
                AnnotationKind::Optional { .. } => "?",
            });
            (variant.name.text.as_str(), payload)
        })
        .collect()
}

#[test]
fn sum_rosters_keep_declared_order_unit_variants_duplicates_and_nesting() {
    let source = "fiber Shape = (A: Real | B: Vector<Real, 3>)\n\
                  fiber Mode = (Binary\n  | Single)\n\
                  fiber Mixed = (Point | Segment: Real | Point | Inner: (C | D: Int))\n";
    let document = ast::parse_document(source).unwrap_or_else(|errors| panic!("{errors:?}"));
    let sums: Vec<_> = document
        .items
        .iter()
        .map(|item| match &item.kind {
            ItemKind::Sum(sum) => {
                assert_name_span(source, &sum.name);
                assert_variant_spans(source, &sum.variants);
                sum
            }
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        roster(&sums[0].variants),
        [("A", Some("Real")), ("B", Some("Vector"))]
    );
    assert_eq!(
        roster(&sums[1].variants),
        [("Binary", None), ("Single", None)]
    );
    assert_eq!(
        roster(&sums[2].variants),
        [
            ("Point", None),
            ("Segment", Some("Real")),
            ("Point", None),
            ("Inner", Some("|")),
        ]
    );
    let inner = sums[2].variants[3].payload.as_ref().unwrap();
    assert_eq!(&source[inner.span.start..inner.span.end], "(C | D: Int)");
    let AnnotationKind::Sum(inner) = &inner.kind else {
        panic!();
    };
    assert_eq!(roster(inner), [("C", None), ("D", Some("Int"))]);
    // A product's components still normalize as a product fiber.
    let document = ast::parse_document("fiber P = (x: Real, y: Real)").unwrap();
    assert!(
        matches!(&document.items[0].kind, ItemKind::Fiber(fiber) if fiber.components.len() == 2)
    );
}

#[test]
fn inline_sums_stand_where_a_fiber_type_does() {
    for (source, written) in [
        ("a: (Point | Segment: Real) = x", "(Point | Segment: Real)"),
        ("f(s: (A | B)) = s", "(A | B)"),
        ("x: List<(A | B: Int)> = l", "(A | B: Int)"),
        ("x: (A | B)|None = none", "(A | B)"),
        ("kind S = {mode: (On | Off)}", "(On | Off)"),
        ("fiber P = (m: (On | Off), v: Real)", "(On | Off)"),
    ] {
        let document =
            ast::parse_document(source).unwrap_or_else(|errors| panic!("{source}: {errors:?}"));
        let debug = format!("{document:?}");
        assert!(debug.contains("Sum(["), "{source}: {debug}");
        let start = source.find(written).unwrap();
        assert!(
            debug.contains(&format!(
                "span: Span {{ start: {start}, end: {} }}",
                start + written.len()
            )),
            "{source}: {debug}"
        );
    }
}

#[test]
fn inline_products_are_components_as_a_declaration_has_them() {
    let source = "fiber P = (pos: (x: Real, at: (i: Int, j: Int)), v: Vector<Real, 3>)";
    let document = ast::parse_document(source).unwrap_or_else(|errors| panic!("{errors:?}"));
    let ItemKind::Fiber(fiber) = &document.items[0].kind else {
        panic!("{document:?}");
    };
    let pos = &fiber.components[0].annotation;
    assert_eq!(
        &source[pos.span.start..pos.span.end],
        "(x: Real, at: (i: Int, j: Int))"
    );
    let AnnotationKind::Product(members) = &pos.kind else {
        panic!("{pos:?}");
    };
    let names: Vec<_> = members.iter().map(|m| m.name.text.as_str()).collect();
    assert_eq!(names, ["x", "at"]);
    let at = &members[1];
    assert_eq!(&source[at.span.start..at.span.end], "at: (i: Int, j: Int)");
    let AnnotationKind::Product(inner) = &at.annotation.kind else {
        panic!("{at:?}");
    };
    assert_eq!(inner.len(), 2);
    assert!(matches!(
        &fiber.components[1].annotation.kind,
        AnnotationKind::Apply { name: NameRef::Local(name), .. } if name.text == "Vector"
    ));
}

#[test]
fn constructors_name_one_variant_under_a_named_or_inline_head() {
    let source = "Shape(A: 1.0)";
    let expr = expression(source);
    assert_expr_spans(source, &expr);
    let ExprKind::Construct {
        head: ConstructorHead::Named(NameRef::Local(head)),
        variant,
        payload: Some(payload),
    } = &expr.kind
    else {
        panic!("{expr:?}");
    };
    assert_eq!((head.text.as_str(), variant.text.as_str()), ("Shape", "A"));
    assert!(matches!(&payload.kind, ExprKind::Number(value) if value == "1.0"));

    let source = "orbit::Shape(B: (X: 1, Y: v + 1))";
    let expr = expression(source);
    assert_expr_spans(source, &expr);
    let ExprKind::Construct {
        head: ConstructorHead::Named(NameRef::Qualified(head)),
        payload: Some(payload),
        ..
    } = &expr.kind
    else {
        panic!("{expr:?}");
    };
    assert_eq!(head.namespace.text, "orbit");
    assert!(matches!(&payload.kind, ExprKind::Product(entries) if entries.len() == 2));

    // An inline roster heads a payload or a unit constructor.
    for (source, variant, has_payload) in [
        ("(A: Real | B)(A: 1.0)", "A", true),
        ("(A: Real | B)(B)", "B", false),
    ] {
        let expr = expression(source);
        assert_expr_spans(source, &expr);
        let ExprKind::Construct {
            head: ConstructorHead::Inline { variants, span },
            variant: written,
            payload,
        } = &expr.kind
        else {
            panic!("{expr:?}");
        };
        assert_eq!(&source[span.start..span.end], "(A: Real | B)");
        assert_eq!(roster(variants), [("A", Some("Real")), ("B", None)]);
        assert_eq!(written.text, variant);
        assert_eq!(payload.is_some(), has_payload);
    }

    // Only name resolution can tell these from calls, products and names.
    assert!(matches!(
        expression("Mode(Binary)").kind,
        ExprKind::Call { .. }
    ));
    assert!(matches!(expression("(B: 1.0)").kind, ExprKind::Product(_)));
    assert!(matches!(expression("Binary").kind, ExprKind::Name(_)));

    // A constructor over an array of payloads is still one constructor.
    let expr = expression("Shape(A: xs)");
    assert!(
        matches!(&expr.kind, ExprKind::Construct { payload: Some(payload), .. } if matches!(payload.kind, ExprKind::Name(_)))
    );
}

#[test]
fn sum_form_errors_are_typed_at_their_spans() {
    for (source, written, expected) in [
        (
            "x = Shape(A: 1, B: 2)",
            "(A: 1, B: 2)",
            FormDiagnosticKind::ConstructorVariantCount { found: 2 },
        ),
        (
            "x = (A: Real | B)(1.0)",
            "(1.0)",
            FormDiagnosticKind::ConstructorWithoutVariant,
        ),
        (
            "x = (A: Real | B)(B, A)",
            "(B, A)",
            FormDiagnosticKind::ConstructorWithoutVariant,
        ),
        (
            "x = (A: Real | B)(_)",
            "(_)",
            FormDiagnosticKind::ConstructorWithoutVariant,
        ),
    ] {
        assert!(
            !cartan_syntax::parse_document(source).has_errors(),
            "{source}"
        );
        let errors = ast::parse_document(source).unwrap_err();
        let [Error::Form(FormDiagnostic { kind, span })] = errors.as_slice() else {
            panic!("{source}: {errors:?}");
        };
        assert_eq!(kind, &expected, "{source}");
        assert_eq!(&source[span.start..span.end], written, "{source}");
    }
    // The grammar refuses one-variant rosters and mixed separators.
    // So are arm guards, literal and alternative arm patterns, and several
    // scrutinees.
    for source in [
        "fiber M = (A | B, C: Real)",
        "fiber M = (A: Real, B | C)",
        "x = match s { A(x) if c { 1 } }",
        "x = match s { 1 { 2 } }",
        "x = match s { A | B { 1 } }",
        "x = match a, b { A { 1 } }",
    ] {
        assert!(
            cartan_syntax::parse_document(source).has_errors(),
            "{source}"
        );
    }
}

fn match_of(source: &str) -> Match {
    let expr = expression(source);
    assert_expr_spans(source, &expr);
    let ExprKind::Match(written) = expr.kind else {
        panic!("{expr:?}");
    };
    *written
}

/// A payload pattern's shape without spans.
fn payload_shape(pattern: &Pattern) -> String {
    match &pattern.kind {
        PatternKind::Name(name) => name.text.clone(),
        PatternKind::Wildcard => "_".into(),
        PatternKind::Components(components) => {
            let items: Vec<_> = components
                .iter()
                .map(|component| {
                    let ComponentKey::Name(key) = &component.key else {
                        panic!();
                    };
                    format!("{}: {}", key.text, payload_shape(&component.pattern))
                })
                .collect();
            format!("({})", items.join(", "))
        }
        other => format!("{other:?}"),
    }
}

#[test]
fn match_arms_keep_order_payload_patterns_and_a_final_else() {
    let source = "match shape(i) { A(x) { x }, B(X: x, Y: y) { x + y }, \
                  C((X: x)) { x }, D(_) { 0 }, Unit { 1 }, A(z) { z }, else { 2 } }";
    let written = match_of(source);
    assert!(matches!(written.scrutinee.kind, ExprKind::Call { .. }));
    let arms: Vec<_> = written
        .arms
        .iter()
        .map(|arm| {
            (
                arm.variant.text.as_str(),
                arm.payload.as_ref().map(payload_shape),
            )
        })
        .collect();
    assert_eq!(
        arms,
        [
            ("A", Some("x".into())),
            ("B", Some("(X: x, Y: y)".into())),
            ("C", Some("(X: x)".into())),
            ("D", Some("_".into())),
            ("Unit", None),
            // A repeated arm is kept for analysis to refuse.
            ("A", Some("z".into())),
        ]
    );
    // The shorthand's payload spans its components; the explicit form its parens.
    let shorthand = written.arms[1].payload.as_ref().unwrap().span;
    assert_eq!(&source[shorthand.start..shorthand.end], "X: x, Y: y");
    let explicit = written.arms[2].payload.as_ref().unwrap().span;
    assert_eq!(&source[explicit.start..explicit.end], "(X: x)");
    let otherwise = written.otherwise.unwrap();
    assert_eq!(
        &source[otherwise.span.start..otherwise.span.end],
        "else { 2 }"
    );

    // Newlines separate arms as commas do, and arms nest. An `else` arm
    // opening a line follows the arm above it.
    let source = "match s {\n  A(x) { match x {\n    P { 1 }\n    Q { 2 }\n  } }\n  B { 3 }\n\n  else { 4 }\n}";
    let written = match_of(source);
    assert_eq!(written.arms.len(), 2);
    assert!(
        matches!(&written.arms[0].body.kind, ExprKind::Match(inner) if inner.arms.len() == 2 && inner.otherwise.is_none())
    );
    assert!(written.otherwise.is_some());

    // An arm's locals keep its body; its result alone is that result.
    let source = "match s { A(x) { y := x + 1\n y * 2 }, B { 3 } }";
    let written = match_of(source);
    let ExprKind::Body(body) = &written.arms[0].body.kind else {
        panic!("{:?}", written.arms[0].body);
    };
    assert!(matches!(
        body.items.as_slice(),
        [BodyItem::Local(_), BodyItem::Result(_)]
    ));
    let three = written.arms[1].body.span;
    assert_eq!(&source[three.start..three.end], "3");

    // Coverage is analysis: an empty or else-only match normalizes.
    assert!(match_of("match s { }").arms.is_empty());
    let written = match_of("match s { else { 1 } }");
    assert!(written.arms.is_empty() && written.otherwise.is_some());
}

#[test]
fn else_arms_stand_once_and_last() {
    for (source, written, first) in [
        (
            "x = match s { else { 1 }, else { 2 } }",
            "else { 2 }",
            "else { 1 }",
        ),
        (
            "x = match s { A { 1 }, else { 2 }, B { 3 } }",
            "B { 3 }",
            "else { 2 }",
        ),
    ] {
        assert!(
            !cartan_syntax::parse_document(source).has_errors(),
            "{source}"
        );
        let errors = ast::parse_document(source).unwrap_err();
        let [Error::Form(FormDiagnostic { kind, span })] = errors.as_slice() else {
            panic!("{source}: {errors:?}");
        };
        let earlier = match kind {
            FormDiagnosticKind::DuplicateElseArm { first_span } => {
                assert!(written.starts_with("else"));
                first_span
            }
            FormDiagnosticKind::ArmAfterElse { else_span } => else_span,
            other => panic!("{source}: {other:?}"),
        };
        assert_eq!(&source[span.start..span.end], written, "{source}");
        assert_eq!(&source[earlier.start..earlier.end], first, "{source}");
    }
}

#[test]
fn struct_entries_take_an_optional_type() {
    for (source, written) in [
        ("kind P = {name: Real|None, n: Int}", "Real|None"),
        ("x: {a: Real|None} = {a: none}", "Real|None"),
        (
            "f(p: {name: Vector<Real, 2>|None}) = 1.0",
            "Vector<Real, 2>|None",
        ),
        ("kind S = {inner: {a: Int|None}}", "Int|None"),
        ("kind S = {mode: (On | Off)|None}", "(On | Off)|None"),
    ] {
        let document =
            ast::parse_document(source).unwrap_or_else(|errors| panic!("{source}: {errors:?}"));
        let mut optionals = Vec::new();
        fn collect(entries: &[StructEntry], into: &mut Vec<(Span, Span)>) {
            for entry in entries {
                match &entry.annotation.kind {
                    AnnotationKind::Optional { none_span, .. } => {
                        into.push((entry.annotation.span, *none_span))
                    }
                    AnnotationKind::Struct(inner) => collect(inner, into),
                    _ => {}
                }
            }
        }
        match &document.items[0].kind {
            ItemKind::Struct(declaration) => collect(&declaration.entries, &mut optionals),
            ItemKind::Binding(Binding {
                annotation:
                    Some(Annotation {
                        kind: AnnotationKind::Struct(entries),
                        ..
                    }),
                ..
            }) => collect(entries, &mut optionals),
            ItemKind::Function(function) => {
                let Some(ParameterAnnotation::Value(Annotation {
                    kind: AnnotationKind::Struct(entries),
                    ..
                })) = &function.parameters[0].annotation
                else {
                    panic!("{source}");
                };
                collect(entries, &mut optionals);
            }
            other => panic!("{source}: {other:?}"),
        }
        let [(whole, none)] = optionals.as_slice() else {
            panic!("{source}: {optionals:?}");
        };
        assert_eq!(&source[whole.start..whole.end], written, "{source}");
        assert_eq!(&source[none.start..none.end], "None", "{source}");
    }
    // `T|None` is still the only union, and one alternative is all it takes.
    // In braces a bar before any other name separates a Sum's variants, so
    // the union is refused where an annotation stands alone.
    let source = "p: Real|Int = 1";
    let errors = ast::parse_document(source).unwrap_err();
    let [Error::Form(FormDiagnostic {
        kind: FormDiagnosticKind::UnionAlternative,
        span,
    })] = errors.as_slice()
    else {
        panic!("{errors:?}");
    };
    assert_eq!(&source[span.start..span.end], "Int");
    assert!(cartan_syntax::parse_document("p: Real|None|None = none").has_errors());
    let source = "kind P = {a: Real|None|None}";
    let errors = ast::parse_document(source).unwrap_err();
    let [Error::Form(FormDiagnostic {
        kind: FormDiagnosticKind::AbsenceVariant,
        span,
    })] = errors.as_slice()
    else {
        panic!("{errors:?}");
    };
    assert_eq!(span.start, source.rfind("None").unwrap());
    // Fiber components still take a bare fiber type.
    assert!(cartan_syntax::parse_document("fiber P = (a: Real|None, b: Real)").has_errors());
}

#[test]
fn unary_plus_reads_as_unary_minus_does() {
    fn unary(expr: &Expr) -> (UnaryOperator, &Expr) {
        let ExprKind::Unary { operator, operand } = &expr.kind else {
            panic!("{expr:?}");
        };
        (*operator, operand)
    }
    for (plus, minus) in [
        ("+0.5", "-0.5"),
        ("+x ^ 2", "-x ^ 2"),
        ("+x of v", "-x of v"),
    ] {
        let (plus, minus) = (expression(plus), expression(minus));
        let (plus_operator, plus_operand) = unary(&plus);
        let (minus_operator, minus_operand) = unary(&minus);
        assert_eq!(
            (plus_operator, minus_operator),
            (UnaryOperator::Plus, UnaryOperator::Negate)
        );
        assert_eq!(plus_operand, minus_operand);
    }
    let source = "[1, -0.5, +0.5]";
    let ExprKind::List(items) = expression(source).kind else {
        panic!();
    };
    assert_eq!(unary(&items[2]).0, UnaryOperator::Plus);
    assert_eq!(&source[items[2].span.start..items[2].span.end], "+0.5");
    // Binary forms are unchanged, and a unary operand follows a binary operator.
    assert!(matches!(
        expression("1 +0.5").kind,
        ExprKind::Binary {
            operator: BinaryOperator::Add,
            ..
        }
    ));
    let ExprKind::Binary { right, .. } = expression("1 + +0.5").kind else {
        panic!();
    };
    assert_eq!(unary(&right).0, UnaryOperator::Plus);
    // A line opening with a sign and whitespace continues the line above;
    // a sign written against its operand begins a fresh item.
    let ExprKind::List(items) = expression("[1\n + 2]").kind else {
        panic!();
    };
    assert!(matches!(
        items.as_slice(),
        [Expr {
            kind: ExprKind::Binary {
                operator: BinaryOperator::Add,
                ..
            },
            ..
        }]
    ));
    let ExprKind::List(items) = expression("[1\n - 2]").kind else {
        panic!();
    };
    assert!(matches!(
        items.as_slice(),
        [Expr {
            kind: ExprKind::Binary {
                operator: BinaryOperator::Subtract,
                ..
            },
            ..
        }]
    ));
    for signed in ["[1\n -2]", "[1\n +2]"] {
        let ExprKind::List(items) = expression(signed).kind else {
            panic!();
        };
        assert_eq!(items.len(), 2, "{signed:?}");
        assert!(
            matches!(items[1].kind, ExprKind::Unary { .. }),
            "{signed:?}"
        );
    }
    // a function written one signed term to a line, the first included:
    // `(+u) - v`
    let document = ast::parse_document("f(u: Real, v: Real) = \n   + u\n   - v\n").unwrap();
    let ItemKind::Function(function) = &document.items[0].kind else {
        panic!("a function");
    };
    let ExprKind::Binary {
        operator: BinaryOperator::Subtract,
        left,
        ..
    } = &function.body.kind
    else {
        panic!("a difference");
    };
    assert!(matches!(
        left.kind,
        ExprKind::Unary {
            operator: UnaryOperator::Plus,
            ..
        }
    ));
}

fn range_parts(expr: &Expr) -> (Option<&Expr>, Option<&Expr>, bool) {
    let ExprKind::Range {
        start,
        end,
        inclusive,
    } = &expr.kind
    else {
        panic!("{expr:?}");
    };
    (start.as_deref(), end.as_deref(), *inclusive)
}

fn binding_value(source: &str) -> Expr {
    let document =
        ast::parse_document(source).unwrap_or_else(|errors| panic!("{source}: {errors:?}"));
    let ItemKind::Binding(binding) = &document.items[0].kind else {
        panic!("{source}");
    };
    assert_expr_spans(source, &binding.value);
    binding.value.clone()
}

#[test]
fn open_ranges_are_ordinary_values() {
    let name = |expr: Option<&Expr>| match expr.map(|expr| &expr.kind) {
        Some(ExprKind::Name(name)) => Some(name.text.clone()),
        None => None,
        other => panic!("{other:?}"),
    };
    for (source, start, end, inclusive) in [
        ("r = ..", None, None, false),
        ("r = ..e", None, Some("e"), false),
        ("r = ..=e", None, Some("e"), true),
        ("r = s..", Some("s"), None, false),
        ("r = s..e", Some("s"), Some("e"), false),
        ("r = s..=e", Some("s"), Some("e"), true),
    ] {
        let value = binding_value(source);
        let (written_start, written_end, written_inclusive) = range_parts(&value);
        assert_eq!(
            (name(written_start), name(written_end), written_inclusive),
            (start.map(String::from), end.map(String::from), inclusive),
            "{source}"
        );
        assert_eq!(&source[value.span.start..], &source[4..], "{source}");
    }
    // A newline after the operator ends the range.
    let document = ast::parse_document("r = 0..\ny = 1").unwrap();
    assert_eq!(document.items.len(), 2);
    // Arguments, conditional arms, parentheses, boxes and subscripts.
    let ExprKind::Call { arguments, .. } = binding_value("x = f(.., 2.., ..=3)").kind else {
        panic!();
    };
    let ends: Vec<_> = arguments
        .iter()
        .map(|argument| {
            let (start, end, inclusive) = range_parts(argument);
            (start.is_some(), end.is_some(), inclusive)
        })
        .collect();
    assert_eq!(
        ends,
        [
            (false, false, false),
            (true, false, false),
            (false, true, true)
        ]
    );
    let ExprKind::If {
        consequence,
        alternative: Some(alternative),
        ..
    } = binding_value("x = if c { s.. } else { .. }").kind
    else {
        panic!();
    };
    assert_eq!(range_parts(&consequence).1, None);
    assert_eq!(range_parts(&alternative).0, None);
    range_parts(&binding_value("x = (..)"));
    let ExprKind::List(axes) = binding_value("x = [.., 0..n periodic, ..=m]").kind else {
        panic!();
    };
    assert!(matches!(axes[1].kind, ExprKind::Periodic(_)));
    let ExprKind::Index { indices, .. } = binding_value("x = a[.., 3]").kind else {
        panic!();
    };
    assert_eq!(range_parts(&indices[0]), (None, None, false));
    // `..` begins no continuation: `[1\n ..8]` keeps two items.
    let ExprKind::List(items) = binding_value("x = [1\n ..8]").kind else {
        panic!();
    };
    assert_eq!(items.len(), 2);
}

#[test]
fn the_range_binds_loosest_and_never_chains() {
    for (source, start, end) in [
        ("x = 0..n - 1", "0", "n - 1"),
        ("x = ..n - 1", "", "n - 1"),
        ("x = a ?? 0..n or b", "a ?? 0", "n or b"),
        ("x = i + 1..=j * 2", "i + 1", "j * 2"),
        ("x = s.. - 1", "s", "- 1"),
    ] {
        let value = binding_value(source);
        let (written_start, written_end, _) = range_parts(&value);
        let text = |expr: Option<&Expr>| {
            expr.map(|expr| source[expr.span.start..expr.span.end].trim().to_string())
                .unwrap_or_default()
        };
        assert_eq!(
            (text(written_start), text(written_end)),
            (start.into(), end.into()),
            "{source}"
        );
    }
    for source in [
        "x = a..b..c",
        "x = a..b..",
        "x = ..a..",
        "x = ..=a..b",
        "x = ..a..b..c",
        "x = a.. ..b",
    ] {
        let errors = ast::parse_document(source).unwrap_err();
        assert!(
            matches!(
                errors.as_slice(),
                [Error::Form(FormDiagnostic {
                    kind: FormDiagnosticKind::RangeChain,
                    ..
                })]
            ),
            "{source}: {errors:?}"
        );
    }
}

#[test]
fn a_leading_range_operator_spells_the_periodic_axis() {
    for (sugar, keyword) in [
        ("x = ..0..n", "x = 0..n periodic"),
        (
            "x = [..0..ny, ..0..nx]",
            "x = [0..ny periodic, 0..nx periodic]",
        ),
        ("x = [..0..n, 0..m]", "x = [0..n periodic, 0..m]"),
        ("x = ..lo..hi + 1", "x = lo..hi + 1 periodic"),
        (
            "x = for i in ..lo..=hi + 1 { i }",
            "x = for i in lo..=hi + 1 periodic { i }",
        ),
        (
            "x = each i in ..0..n { i }",
            "x = each i in 0..n periodic { i }",
        ),
        (
            "x = reduce s := 0 for i in ..0..n { s + i }",
            "x = reduce s := 0 for i in 0..n periodic { s + i }",
        ),
    ] {
        assert_eq!(
            without_spans(&binding_value(sugar)),
            without_spans(&binding_value(keyword)),
            "{sugar}"
        );
    }
    let source = "x = [..0..n + 1, ..m]";
    let ExprKind::List(axes) = binding_value(source).kind else {
        panic!();
    };
    let ExprKind::Periodic(axis) = &axes[0].kind else {
        panic!("{axes:?}");
    };
    assert_eq!(&source[axes[0].span.start..axes[0].span.end], "..0..n + 1");
    assert_eq!(&source[axis.span.start..axis.span.end], "0..n + 1");
    assert!(matches!(range_parts(&axes[1]), (None, Some(_), false)));
    let source = "x = ..0..n periodic";
    assert_eq!(
        ast::parse_document(source).unwrap_err(),
        [Error::Form(FormDiagnostic {
            kind: FormDiagnosticKind::PeriodicTwice,
            span: Span {
                start: 4,
                end: source.len()
            }
        })]
    );
}

#[test]
fn each_preserves_ordered_walk_binders_body_and_utf8_spans() {
    let source = "label = \"λ\"\nmain = each [x, _] in xs { y := +x\n y * 2 }";
    let document = ast::parse_document(source).unwrap();
    let ItemKind::Binding(binding) = &document.items[1].kind else {
        panic!()
    };
    assert_expr_spans(source, &binding.value);
    let ExprKind::Each(walk) = &binding.value.kind else {
        panic!()
    };
    assert_eq!(
        &source[binding.value.span.start..binding.value.span.end],
        "each [x, _] in xs { y := +x\n y * 2 }"
    );
    let PatternKind::List(patterns) = &walk.binder.kind else {
        panic!()
    };
    assert_eq!(patterns.len(), 2);
    assert!(matches!(patterns[1].kind, PatternKind::Wildcard));
    assert_eq!(
        &source[walk.collection.span.start..walk.collection.span.end],
        "xs"
    );
    let ExprKind::Body(body) = &walk.body.kind else {
        panic!()
    };
    assert!(matches!(
        body.items.as_slice(),
        [BodyItem::Local(_), BodyItem::Result(_)]
    ));
}

#[test]
fn each_is_distinct_from_for_and_nests_without_collection_elaboration() {
    let ExprKind::Each(walk) = expression("each x in 0..n x + 1").kind else {
        panic!()
    };
    assert!(matches!(walk.collection.kind, ExprKind::Range { .. }));
    assert!(matches!(walk.body.kind, ExprKind::Binary { .. }));
    let ExprKind::Each(walk) = expression("each x in xs { each y in ys { x + y } }").kind else {
        panic!()
    };
    let ExprKind::Body(body) = &walk.body.kind else {
        panic!()
    };
    assert!(matches!(
        &body.items[0],
        BodyItem::Result(Expr {
            kind: ExprKind::Each(_),
            ..
        })
    ));
    assert!(matches!(
        expression("for x in 0..n { x }").kind,
        ExprKind::For(_)
    ));
    // Syntax preserves even collections whose semantic eligibility is undecided.
    assert!(matches!(
        expression("each x in [] { x }").kind,
        ExprKind::Each(_)
    ));
}

#[test]
fn each_keeps_body_validation_and_rejects_map_entry_surface() {
    let errors = ast::parse_expression("each x in xs { a := x }").unwrap_err();
    assert!(matches!(
        &errors[0],
        Error::Form(FormDiagnostic {
            kind: FormDiagnosticKind::BodyResultCount { found: 0 },
            ..
        })
    ));
    assert!(ast::parse_expression("each k in ks { k => 1 }").is_err());
    assert!(ast::parse_expression("each x xs { x }").is_err());
}

#[test]
fn tuple_annotations_keep_nested_slots_and_unexpanded_widths() {
    let source = "label = \"λ\"\nvalue: [Int, [Real; 100000000000000000000], List<Real>] = []";
    let document = ast::parse_document(source).unwrap();
    let ItemKind::Binding(binding) = &document.items[1].kind else {
        panic!()
    };
    let annotation = binding.annotation.as_ref().unwrap();
    let text = |span: Span| &source[span.start..span.end];
    assert_eq!(
        text(annotation.span),
        "[Int, [Real; 100000000000000000000], List<Real>]"
    );
    let AnnotationKind::Tuple(items) = &annotation.kind else {
        panic!()
    };
    assert_eq!(items.len(), 3);
    assert_eq!(text(items[0].span), "Int");
    let AnnotationKind::TupleRepeat {
        item,
        width: TupleWidth::Number(width),
    } = &items[1].kind
    else {
        panic!()
    };
    assert_eq!(text(item.span), "Real");
    assert_eq!(text(width.span), width.text);
    assert_eq!(width.text, "100000000000000000000");
    assert!(matches!(items[2].kind, AnnotationKind::Apply { .. }));
    for (written, expected) in [("[Real; n]", "n"), ("[Real; _]", "_")] {
        let f = function(&format!("f(x: {written}) = x"));
        let Some(ParameterAnnotation::Value(Annotation {
            kind:
                AnnotationKind::TupleRepeat {
                    width: TupleWidth::Name(name),
                    ..
                },
            ..
        })) = &f.parameters[0].annotation
        else {
            panic!()
        };
        assert_eq!(name.text, expected);
    }
    // Numeric validity and zero-width eligibility are graph decisions.
    for width in ["0", "1.5", "1e3"] {
        let f = function(&format!("f(x: [Int; {width}]) = x"));
        assert!(matches!(
            f.parameters[0].annotation,
            Some(ParameterAnnotation::Value(Annotation {
                kind: AnnotationKind::TupleRepeat { .. },
                ..
            }))
        ));
    }
}

#[test]
fn tuple_annotations_reach_value_and_signature_slots_without_grammar_widening() {
    for source in [
        "state x: [Int, Real] = [1, 2.0]",
        "x = { y: [Int, Int] := [1, 2]\n y }",
        "kind S = {pair: [Int, Real]}",
        "f(g: [Int; 2] -> [Real, Int]) = 1",
        "f(x: List<[Int, Real]>) = x",
    ] {
        let parsed = ast::parse_document(source);
        assert!(parsed.is_ok(), "{source}: {parsed:?}");
    }
    // The existing grammar requires an entry and a width token after `;`.
    assert!(ast::parse_document("x: [] = []").is_err());
    assert!(ast::parse_document("x: [Int;] = []").is_err());
}

#[test]
fn repeated_tuple_annotations_on_leading_locals_preserve_nested_types_and_spans() {
    for ty in [
        "[Int; 2]",
        "[[Int; 2]; n]",
        "[Real; _]",
        "List<[Int; 2]>",
        "[Int; 2]|None",
    ] {
        let source = format!("label = \"λ\"\nx = {{ y: {ty} := value\n y }}");
        let document = ast::parse_document(&source).unwrap();
        let ItemKind::Binding(binding) = &document.items[1].kind else {
            panic!()
        };
        assert_expr_spans(&source, &binding.value);
        let ExprKind::Body(body) = &binding.value.kind else {
            panic!()
        };
        let BodyItem::Local(local) = &body.items[0] else {
            panic!()
        };
        let annotation = local.annotation.as_ref().unwrap();
        assert_eq!(&source[annotation.span.start..annotation.span.end], ty);
    }
    assert!(matches!(
        expression("{ values: [1, 2] }").kind,
        ExprKind::Map(_)
    ));
    for source in ["[1; 2]", "{ values: [1; 2] }", "{ values: [Int; 2] }"] {
        let errors = ast::parse_expression(source).unwrap_err();
        assert!(
            matches!(errors.as_slice(), [Error::Grammar(_)]),
            "{source}: {errors:?}"
        );
    }
}

#[test]
fn require_is_an_ordinary_name_that_asserts_nothing() {
    // standing alone it is the document's value, which this AST refuses, and
    // in a body it is one more result
    let errors = ast::parse_document("require(a and b, \"both\")").unwrap_err();
    assert!(
        matches!(
            errors.as_slice(),
            [Error::Form(FormDiagnostic {
                kind: FormDiagnosticKind::UnsupportedConstruct { kind },
                ..
            })] if kind == "bare_expression"
        ),
        "{errors:?}"
    );
    let errors = ast::parse_document("f(x) = {\n  require(x > 0)\n  x * 2\n}").unwrap_err();
    assert!(
        matches!(
            errors.as_slice(),
            [Error::Form(FormDiagnostic {
                kind: FormDiagnosticKind::BodyResultCount { found: 2 },
                ..
            })]
        ),
        "{errors:?}"
    );
    // as an expression it is an ordinary call
    assert!(matches!(
        expression("require(x > 0)").kind,
        ExprKind::Call { function: NameRef::Local(name), .. } if name.text == "require"
    ));
    // it names a binding or a function as any word does
    let document = document("require = 3\nrequired(x) = x\nrequire(x) = x + require\n");
    assert!(matches!(&document.items[0].kind, ItemKind::Binding(_)));
    assert!(
        matches!(&document.items[2].kind, ItemKind::Function(function) if function.name.text == "require")
    );
}

fn document(source: &str) -> Document {
    ast::parse_document(source).unwrap_or_else(|errors| panic!("{source:?}: {errors:?}"))
}

fn assert_prose(source: &str, prose: &Prose, text: &str) {
    assert_eq!(prose.text, text);
    let written = &source[prose.span.start..prose.span.end];
    assert!(written.starts_with("\"\"\"") && written.ends_with("\"\"\""));
}

#[test]
fn documentation_strings_are_the_prose_of_the_document_or_the_next_declaration() {
    let source = r#"# A comment does not take the first place.
"""
The two-body problem: elements to point masses.

Units are the caller's.
"""

use std::*

"""
The orbit, in elements: the total mass
  and the semi-major axis.
"""
fiber Elements = (mass: Real, a: Real)

"""The mean motion."""
frequency((mass, a): Elements) = sqrt(mass / a^3)

    """  Its mass ratio. \n is no escape.  """
param q = 0.25
"""A Mode."""
fiber Mode = (Circular | Eccentric: Real)
"""A Point."""
kind Point = {x: Real}
"""A pair."""
[a, b] = [1, 2]
period(o: Elements) = 1
"#;
    let document = document(source);
    assert_prose(
        source,
        document.prose.as_ref().unwrap(),
        "The two-body problem: elements to point masses.\n\nUnits are the caller's.",
    );
    let prose: Vec<_> = document
        .items
        .iter()
        .map(|item| item.prose.as_ref().map(|prose| prose.text.as_str()))
        .collect();
    assert_eq!(
        prose,
        [
            None,
            Some("The orbit, in elements: the total mass\n  and the semi-major axis."),
            Some("The mean motion."),
            Some(r"Its mass ratio. \n is no escape.  "),
            Some("A Mode."),
            Some("A Point."),
            Some("A pair."),
            None,
        ]
    );
    for item in &document.items {
        // The item's span is the declaration alone.
        assert!(!source[item.span.start..item.span.end].contains("\"\"\""));
        if let Some(prose) = &item.prose {
            assert_prose(source, prose, &prose.text);
            assert!(prose.span.end < item.span.start);
        }
    }
    let fiber = &document.items[1];
    assert!(matches!(&fiber.kind, ItemKind::Fiber(fiber) if fiber.name.text == "Elements"));
    let prose = fiber.prose.as_ref().unwrap();
    assert_eq!(prose.span.start, source.find("\"\"\"\nThe orbit").unwrap());
    assert!(matches!(document.items[4].kind, ItemKind::Sum(_)));

    // The first item is the document's prose even directly above a declaration.
    let document = self::document("\"\"\"Only prose.\"\"\"\nx = 1\n");
    assert_eq!(document.prose.unwrap().text, "Only prose.");
    assert_eq!(document.items[0].prose, None);
    let document = self::document("\"\"\"\"\"\"\n");
    assert_eq!(document.prose.unwrap().text, "");
    assert!(document.items.is_empty());
}

#[test]
fn documentation_before_anything_but_a_declaration_is_refused() {
    for (source, next) in [
        (
            "x = 1\n\"\"\"Imports.\"\"\"\nuse std::*\n",
            Some("use std::*"),
        ),
        (
            "state t = 0\n\"\"\"Step.\"\"\"\nstep {\n  t <- t + 1\n}\n",
            Some("step {\n  t <- t + 1\n}"),
        ),
        ("x = 1\n\"\"\"Trailing.\"\"\"\n", None),
        (
            "x = 1\n\"\"\"One.\"\"\"\n\"\"\"Two.\"\"\"\ny = 2\n",
            Some("\"\"\"Two.\"\"\""),
        ),
    ] {
        let errors = ast::parse_document(source).unwrap_err();
        let [Error::Form(FormDiagnostic {
            kind: FormDiagnosticKind::MisplacedDocumentation { next_span },
            span,
        })] = errors.as_slice()
        else {
            panic!("{source:?}: {errors:?}")
        };
        assert!(
            source[span.start..span.end].starts_with("\"\"\""),
            "{source:?}"
        );
        assert_eq!(
            next_span.map(|next| &source[next.start..next.end]),
            next,
            "{source:?}"
        );
    }
}

#[test]
fn qualified_type_names_and_constructor_heads_keep_their_namespace() {
    let source = "potential(x: Vector<Real, 2>, binary: orbit::Binary) = 1\n\
                  elements: orbit::Pair<orbit::Real, 2>|None = orbit::Elements(1.0, q)\n";
    let document = document(source);
    let ItemKind::Function(function) = &document.items[0].kind else {
        panic!()
    };
    let Some(ParameterAnnotation::Value(annotation)) = &function.parameters[1].annotation else {
        panic!()
    };
    let AnnotationKind::Named(NameRef::Qualified(name)) = &annotation.kind else {
        panic!("{annotation:?}")
    };
    assert_qualified_spans(source, name);
    assert_eq!(
        (name.namespace.text.as_str(), name.members[0].text.as_str()),
        ("orbit", "Binary")
    );
    assert_eq!(
        &source[annotation.span.start..annotation.span.end],
        "orbit::Binary"
    );
    assert_eq!(annotation.span, name.span);

    let ItemKind::Binding(binding) = &document.items[1].kind else {
        panic!()
    };
    let Some(Annotation {
        kind: AnnotationKind::Optional { value, .. },
        ..
    }) = &binding.annotation
    else {
        panic!()
    };
    let AnnotationKind::Apply {
        name: NameRef::Qualified(name),
        arguments,
    } = &value.kind
    else {
        panic!("{value:?}")
    };
    assert_eq!(&source[name.span.start..name.span.end], "orbit::Pair");
    assert!(matches!(
        &arguments[0],
        TypeArgument::Type(Annotation {
            kind: AnnotationKind::Named(NameRef::Qualified(real)),
            ..
        }) if &source[real.span.start..real.span.end] == "orbit::Real"
    ));
    // A positional constructor is a call, its head the same qualified name.
    let ExprKind::Call {
        function: NameRef::Qualified(head),
        arguments,
    } = &binding.value.kind
    else {
        panic!("{:?}", binding.value)
    };
    assert_eq!(&source[head.span.start..head.span.end], "orbit::Elements");
    assert_eq!(arguments.len(), 2);
    assert_expr_spans(source, &binding.value);
}

/// A comment ending the text, with or without a newline after it, changes
/// nothing a document or an expression parses to: the uncommented text is
/// the reference, so every span is compared as well as acceptance.
#[test]
fn a_comment_may_end_the_text_with_or_without_a_newline() {
    let uncommented = |source: &str| -> String {
        source
            .split('\n')
            .map(|line| line.split_once('#').map_or(line, |(code, _)| code))
            .collect::<Vec<_>>()
            .join("\n")
    };
    for source in [
        "a = 1 # one",
        "a = 1\n# the end",
        "# only a comment",
        "a = 1\n\n\n# after blank lines",
    ] {
        for ending in ["", "\n"] {
            let written = format!("{source}{ending}");
            let reference = document(&uncommented(&written));
            assert_eq!(document(&written).items, reference.items, "{written:?}");
            // The comment stands inside the one root node.
            let tree = cartan_syntax::parse_document(&written);
            assert_eq!(tree.root.kind, "source_file");
            assert!(tree
                .root
                .children
                .iter()
                .all(|child| child.kind != "source_file"));
            assert_eq!(
                tree.root
                    .children
                    .iter()
                    .filter(|child| child.kind == "comment")
                    .count(),
                1
            );
        }
    }
    // The expression entry point reads one line, and a comment ending it is
    // the line's: a newline after it is read as it is with no comment.
    assert_eq!(expression("gamma * 2 # twice"), expression("gamma * 2"));
    assert_eq!(
        ast::parse_expression("gamma * 2 # twice\n").is_ok(),
        ast::parse_expression("gamma * 2\n").is_ok()
    );
}

/// A State declares a type, a default or both; one without a default has its
/// initial value written in an `init` block, which analysis checks.
#[test]
fn a_state_declares_a_type_a_default_or_both() {
    let source = "state iter: Int = 0\nstate cons: Array<Conserved, 1>\nstate t = 0.5\nstate held: Real (locked when running)\n";
    let parsed = document(source);
    let states: Vec<_> = parsed
        .items
        .iter()
        .map(|item| match &item.kind {
            ItemKind::State(state) => (
                state.name.text.as_str(),
                state
                    .annotation
                    .as_ref()
                    .map(|annotation| spelled(source, annotation.span)),
                state
                    .default
                    .as_ref()
                    .map(|default| spelled(source, default.span)),
                state.lock.is_some(),
            ),
            _ => panic!("{item:?}"),
        })
        .collect();
    assert_eq!(
        states,
        [
            ("iter", Some("Int"), Some("0"), false),
            ("cons", Some("Array<Conserved, 1>"), None, false),
            ("t", None, Some("0.5"), false),
            ("held", Some("Real"), None, true),
        ]
    );
    assert_eq!(
        spelled(source, parsed.items[1].span),
        "state cons: Array<Conserved, 1>"
    );
    // a State stating neither a type nor a default is not written
    let errors = ast::parse_document("state x").unwrap_err();
    assert!(
        matches!(
            errors.as_slice(),
            [Error::Grammar(cartan_syntax::Diagnostic {
                kind: cartan_syntax::DiagnosticKind::Stated {
                    rule: cartan_syntax::Rule::PortValue,
                    ..
                },
                ..
            })]
        ),
        "{errors:?}"
    );
    // a State carries documentation, as a binding does
    let parsed = document("x = 1\n\"\"\"The mesh.\"\"\"\nstate cons: Array<Real, 1>");
    assert_eq!(parsed.items[1].prose.as_ref().unwrap().text, "The mesh.");
}

/// A State's lock clause is carried with its condition rather than refused or
/// dropped, and its condition is normalized as any other expression.
#[test]
fn a_state_carries_its_lock_clause_and_condition() {
    let source = "state nj = 200 (locked when cons != none)\n\
                  state time: Real|None = none (locked when\n  running)\n\
                  param n = 1\n";
    let document = document(source);
    let text = |span: Span| &source[span.start..span.end];
    let locks: Vec<_> = document
        .items
        .iter()
        .map(|item| match &item.kind {
            ItemKind::State(state) => {
                let lock = state.lock.as_ref().unwrap();
                // The item covers the clause; the default does not.
                assert_eq!(item.span.end, lock.span.end);
                assert!(state.default.as_ref().unwrap().span.end < lock.span.start);
                Some((text(lock.span), text(lock.condition.span)))
            }
            // A Param is a binding, which has no lock.
            ItemKind::Binding(binding) if binding.kind == BindingKind::Parameter => None,
            _ => panic!("{item:?}"),
        })
        .collect();
    assert_eq!(
        locks,
        [
            Some(("(locked when cons != none)", "cons != none")),
            Some(("(locked when\n  running)", "running")),
            None,
        ]
    );
    let ItemKind::State(StateDeclaration {
        lock: Some(lock), ..
    }) = &document.items[0].kind
    else {
        panic!()
    };
    assert!(matches!(
        lock.condition.kind,
        ExprKind::Binary {
            operator: BinaryOperator::NotEqual,
            ..
        }
    ));
    // A malformed condition is the condition's own form diagnostic.
    let source = "state n = 1 (locked when 1 < 2 < 3)";
    let errors = ast::parse_document(source).unwrap_err();
    let [Error::Form(FormDiagnostic {
        kind: FormDiagnosticKind::ComparisonChain,
        span,
    })] = errors.as_slice()
    else {
        panic!("{errors:?}")
    };
    assert_eq!(&source[span.start..span.end], "1 < 2 < 3");
    // A clause without `when` and a condition never reaches the tree.
    for (source, at) in [
        ("state n = 1 (locked)", 19),
        ("state n = 1 (locked when)", 24),
    ] {
        let errors = ast::parse_document(source).unwrap_err();
        assert!(
            matches!(
                errors.as_slice(),
                [Error::Grammar(cartan_syntax::Diagnostic {
                    kind: cartan_syntax::DiagnosticKind::Stated {
                        rule: cartan_syntax::Rule::LockCondition,
                        ..
                    },
                    span: Span { start, .. },
                    ..
                })] if *start == at
            ),
            "{source:?}: {errors:?}"
        );
    }
}

/// The lock clause breaks anywhere inside its parentheses, as a bracketed run
/// does, but its `(` stays on the initial's line: a line opening with `(`
/// begins an item, so a parenthesized item after a declaration stays one.
#[test]
fn a_lock_clause_breaks_only_inside_its_parentheses() {
    for source in [
        "state s = 0 (\n  locked when c\n)",
        "state s = 0 (locked when c\n)",
        "state s = 0 (locked\n  when c)",
        "state s = 0 (locked when\n  c)",
    ] {
        let document = document(source);
        let ItemKind::State(StateDeclaration {
            lock: Some(lock), ..
        }) = &document.items[0].kind
        else {
            panic!("{source:?}: {document:?}")
        };
        assert!(source[lock.span.start..].starts_with('('), "{source:?}");
        assert_eq!(lock.span.end, source.len(), "{source:?}");
        assert_eq!(
            &source[lock.condition.span.start..lock.condition.span.end],
            "c"
        );
    }
    let errors = ast::parse_document("state s = 0\n  (locked when c)").unwrap_err();
    assert!(
        matches!(errors.as_slice(), [Error::Grammar(_)]),
        "{errors:?}"
    );
    let source = "state s = f\n(a)";
    let errors = ast::parse_document(source).unwrap_err();
    let [Error::Form(FormDiagnostic {
        kind: FormDiagnosticKind::UnsupportedConstruct { kind },
        span,
    })] = errors.as_slice()
    else {
        panic!("{errors:?}")
    };
    assert_eq!(
        (kind.as_str(), &source[span.start..span.end]),
        ("bare_expression", "(a)")
    );
}

/// A partly bad document reports every error, in source order: the grammar's
/// for the items it could not read and the form errors of those it could.
#[test]
fn a_partly_bad_document_reports_every_error_in_source_order() {
    let source = "x = 1 2\ny = a < b < c\nz = (\n";
    let errors = ast::parse_document(source).unwrap_err();
    let found: Vec<_> = errors
        .iter()
        .map(|error| match error {
            Error::Grammar(_) => ("grammar", error.span().start),
            Error::Form(form) => {
                assert_eq!(form.kind, FormDiagnosticKind::ComparisonChain);
                ("form", error.span().start)
            }
        })
        .collect();
    assert_eq!(
        found,
        [
            ("grammar", source.find('2').unwrap()),
            ("form", source.find('a').unwrap()),
            ("grammar", source.len()),
        ]
    );
}

#[test]
fn a_protocol_names_a_signature_or_a_struct_of_them_and_is_written_literally_too() {
    fn item(source: &str) -> ItemKind {
        let document = ast::parse_document(source).unwrap_or_else(|e| panic!("{source}: {e:?}"));
        document.items.into_iter().next().unwrap().kind
    }
    // a signature, in both spellings
    for (source, arguments) in [
        ("protocol K = Real -> Real", 1),
        ("protocol R = (Cons, Cons) -> Cons", 2),
        ("protocol Z = () -> Real", 0),
    ] {
        let ItemKind::Protocol(protocol) = item(source) else {
            panic!("{source}")
        };
        let AnnotationKind::Signature(signature) = &protocol.annotation.kind else {
            panic!("{source}: {:?}", protocol.annotation.kind)
        };
        assert_eq!(signature.arguments.len(), arguments, "{source}");
        assert_eq!(
            &source[protocol.annotation.span.start..protocol.annotation.span.end],
            source.split_once("= ").unwrap().1,
            "{source}"
        );
    }
    // a struct whose entries are signatures and kinds, in the order written
    let source = "protocol Physics = {gamma: Real, pressure: (Real, Real) -> Real, \
                  sound: Cons -> Real, far: Real | None}";
    let ItemKind::Protocol(protocol) = item(source) else {
        panic!("{source}")
    };
    assert_eq!(protocol.name.text, "Physics");
    let AnnotationKind::Struct(entries) = &protocol.annotation.kind else {
        panic!("{:?}", protocol.annotation.kind)
    };
    let shapes: Vec<_> = entries
        .iter()
        .map(|entry| {
            let shape = match &entry.annotation.kind {
                AnnotationKind::Signature(signature) => signature.arguments.len().to_string(),
                AnnotationKind::Optional { .. } => "optional".into(),
                AnnotationKind::Named(_) => "named".into(),
                other => panic!("{other:?}"),
            };
            (entry.name.text.as_str(), shape)
        })
        .collect();
    assert_eq!(
        shapes,
        [
            ("gamma", "named".to_string()),
            ("pressure", "2".to_string()),
            ("sound", "1".to_string()),
            ("far", "optional".to_string()),
        ]
    );
    let AnnotationKind::Signature(pressure) = &entries[1].annotation.kind else {
        unreachable!()
    };
    assert_eq!(
        &source[pressure.span.start..pressure.span.end],
        "(Real, Real) -> Real"
    );
    // a name for a kind is a protocol too
    let ItemKind::Protocol(point) = item("protocol Scalar = Real") else {
        panic!()
    };
    assert!(matches!(point.annotation.kind, AnnotationKind::Named(_)));
    // the literal stands wherever the name does: a parameter's annotation
    for (source, literal) in [
        ("face(p: Physics, l: Cons) = 1", false),
        (
            "face(p: {pressure: Cons -> Real, gamma: Real}, l: Cons) = 1",
            true,
        ),
    ] {
        let ItemKind::Function(function) = item(source) else {
            panic!("{source}")
        };
        let Some(ParameterAnnotation::Value(annotation)) = &function.parameters[0].annotation
        else {
            panic!("{source}")
        };
        match &annotation.kind {
            AnnotationKind::Named(_) => assert!(!literal, "{source}"),
            AnnotationKind::Struct(entries) => {
                assert!(literal, "{source}");
                assert!(matches!(
                    entries[0].annotation.kind,
                    AnnotationKind::Signature(_)
                ));
                assert!(matches!(
                    entries[1].annotation.kind,
                    AnnotationKind::Named(_)
                ));
            }
            other => panic!("{source}: {other:?}"),
        }
    }
    // a signature still nests no signature
    let errors = ast::parse_document("protocol H = (Real -> Real) -> Real").unwrap_err();
    assert!(
        matches!(
            errors.as_slice(),
            [Error::Form(FormDiagnostic {
                kind: FormDiagnosticKind::SignatureOutsideParameter {
                    position: SignaturePosition::SignatureArgument,
                    ..
                },
                ..
            })]
        ),
        "{errors:?}"
    );
}

/// The one form error a document gives.
fn form_error(source: &str) -> (FormDiagnosticKind, Span) {
    let errors = ast::parse_document(source).unwrap_err();
    let [Error::Form(FormDiagnostic { kind, span })] = errors.as_slice() else {
        panic!("{source}: {errors:?}");
    };
    (kind.clone(), *span)
}

/// `kind` names a braced kind and its separator says which: `,` or a
/// newline for a struct's entries, `|` for a Sum's variants.
#[test]
fn kind_names_a_struct_or_a_braced_sum_by_its_separator() {
    let source = "kind Pair = {x: Int, y: Int}\nkind Outcome = {ok: Int | retry}\n";
    let parsed = document(source);
    let ItemKind::Struct(pair) = &parsed.items[0].kind else {
        panic!("{:?}", parsed.items[0]);
    };
    assert_eq!(pair.name.text, "Pair");
    let entries: Vec<_> = pair
        .entries
        .iter()
        .map(|entry| &source[entry.span.start..entry.span.end])
        .collect();
    assert_eq!(entries, ["x: Int", "y: Int"]);
    let ItemKind::SumKind(outcome) = &parsed.items[1].kind else {
        panic!("{:?}", parsed.items[1]);
    };
    assert_eq!(outcome.name.text, "Outcome");
    assert_eq!(
        roster(&outcome.variants),
        [("ok", Some("Int")), ("retry", None)]
    );
    let variants: Vec<_> = outcome
        .variants
        .iter()
        .map(|variant| &source[variant.span.start..variant.span.end])
        .collect();
    assert_eq!(variants, ["ok: Int", "retry"]);
    // a bar may open a line or end one
    for source in [
        "kind Outcome = {\n    ok: Int\n    | retry\n}",
        "kind Outcome = {\n    ok: Int |\n    retry\n}",
    ] {
        let parsed = document(source);
        let ItemKind::SumKind(outcome) = &parsed.items[0].kind else {
            panic!("{source}");
        };
        assert_eq!(
            roster(&outcome.variants),
            [("ok", Some("Int")), ("retry", None)]
        );
    }
    // a newline separates a struct's entries as a comma does
    let parsed = document("kind Pair = {\n    x: Int\n    y: Int\n}");
    assert!(matches!(&parsed.items[0].kind, ItemKind::Struct(pair) if pair.entries.len() == 2));
    // documentation belongs to a braced Sum as to any declaration
    let parsed =
        document("\"\"\"A Sum.\"\"\"\nx = 1\n\"\"\"Outcomes.\"\"\"\nkind O = {ok: Int | retry}");
    assert!(parsed.items[1].prose.is_some());
}

/// `struct` is a name like any other, and the retired declaration is an
/// ordinary binding written without its `=`.
#[test]
fn struct_is_an_ordinary_name() {
    let parsed = document("struct = 3\nmain = struct\n");
    let ItemKind::Binding(binding) = &parsed.items[0].kind else {
        panic!("{:?}", parsed.items[0]);
    };
    assert!(matches!(&binding.pattern.kind, PatternKind::Name(name) if name.text == "struct"));
    let ItemKind::Binding(main) = &parsed.items[1].kind else {
        panic!("{:?}", parsed.items[1]);
    };
    assert!(matches!(&main.value.kind, ExprKind::Name(name) if name.text == "struct"));
    let errors = ast::parse_document("struct P = {x: Int}").unwrap_err();
    let [Error::Grammar(diagnostic)] = errors.as_slice() else {
        panic!("{errors:?}");
    };
    assert!(
        matches!(
            diagnostic.kind,
            cartan_syntax::DiagnosticKind::Stated {
                rule: cartan_syntax::Rule::BindingValue,
                ..
            }
        ),
        "{diagnostic:?}"
    );
    // `kind` is reserved now
    assert!(ast::parse_document("kind = 3").is_err());
}

/// Braces describe a general kind and parens a fiber, whatever the members
/// hold: an all-fiber braced Sum is a braced Sum.
#[test]
fn a_braced_sum_stays_apart_from_a_sum_fiber() {
    let parsed = document(
        "fiber F = (ok: Real | retry)\nkind K = {ok: Real | retry}\n\
         f: (ok: Real | retry) = x\nk: {ok: Real | retry} = x\n",
    );
    assert!(matches!(&parsed.items[0].kind, ItemKind::Sum(_)));
    assert!(matches!(&parsed.items[1].kind, ItemKind::SumKind(_)));
    let annotation = |item: &Item| match &item.kind {
        ItemKind::Binding(Binding {
            annotation: Some(annotation),
            ..
        }) => annotation.kind.clone(),
        _ => panic!("{item:?}"),
    };
    assert!(matches!(
        annotation(&parsed.items[2]),
        AnnotationKind::Sum(_)
    ));
    let AnnotationKind::SumKind(variants) = annotation(&parsed.items[3]) else {
        panic!("{:?}", parsed.items[3]);
    };
    assert_eq!(roster(&variants), [("ok", Some("Real")), ("retry", None)]);
    // a braced Sum's payload may be any kind, an Array or a braced kind
    let parsed = document("kind T = {success: Array<Real, 1> | inner: {a: Int} | retry}");
    let ItemKind::SumKind(trial) = &parsed.items[0].kind else {
        panic!();
    };
    assert_eq!(
        roster(&trial.variants),
        [
            ("success", Some("Array")),
            ("inner", Some("{}")),
            ("retry", None)
        ]
    );
}

/// `| None` after an annotated member is its absence alternative, never a
/// variant, so it does not make a roster a Sum.
#[test]
fn none_after_a_braced_member_is_its_absence_alternative() {
    let source = "kind O = {ok: Int | None | retry}";
    let parsed = document(source);
    let ItemKind::SumKind(outcome) = &parsed.items[0].kind else {
        panic!("{:?}", parsed.items[0]);
    };
    assert_eq!(
        roster(&outcome.variants),
        [("ok", Some("?")), ("retry", None)]
    );
    let payload = outcome.variants[0].payload.as_ref().unwrap();
    assert_eq!(&source[payload.span.start..payload.span.end], "Int | None");
    assert_eq!(
        &source[outcome.variants[0].span.start..outcome.variants[0].span.end],
        "ok: Int | None"
    );
    for source in [
        "kind P = {y: Real | None}",
        "kind P = {y: Real | None, n: Int}",
        "kind P = {\n    y: Real\n    | None\n    n: Int\n}",
    ] {
        let parsed = document(source);
        let ItemKind::Struct(declaration) = &parsed.items[0].kind else {
            panic!("{source}: {:?}", parsed.items[0]);
        };
        assert!(
            matches!(
                &declaration.entries[0].annotation.kind,
                AnnotationKind::Optional { none_span, .. }
                    if &source[none_span.start..none_span.end] == "None"
            ),
            "{source}"
        );
    }
    // a `None` that follows no annotated member is no member
    for source in [
        "kind B = {a | None}",
        "kind B = {None | a}",
        "kind B = {a: Real | None | None}",
        "kind B = {a: Int, None}",
    ] {
        let (kind, span) = form_error(source);
        assert_eq!(kind, FormDiagnosticKind::AbsenceVariant, "{source}");
        assert_eq!(&source[span.start..span.end], "None", "{source}");
    }
}

/// A roster writes one separator, a struct's entries each state a kind, and
/// a Sum's payload carries data rather than a function.
#[test]
fn a_braced_roster_states_one_form() {
    for (source, separator) in [
        ("kind B = {a: Int | b: Int, c: Int}", ","),
        ("kind B = {a: Int, b: Int | c}", "|"),
        ("kind B = {a: Int\n    b | c}", "|"),
    ] {
        let (kind, span) = form_error(source);
        assert_eq!(kind, FormDiagnosticKind::MixedSeparators, "{source}");
        assert_eq!(&source[span.start..span.end], separator, "{source}");
    }
    for source in ["kind B = {a: Int, b}", "kind B = {b}", "x: {b} = 1"] {
        let (kind, span) = form_error(source);
        assert_eq!(kind, FormDiagnosticKind::UntypedEntry, "{source}");
        assert_eq!(&source[span.start..span.end], "b", "{source}");
    }
    for source in [
        "kind O = {retry | f: (Real) -> Real}",
        "g(o: {retry | f: (Real) -> Real}) = 1",
    ] {
        let (kind, span) = form_error(source);
        assert!(
            matches!(
                kind,
                FormDiagnosticKind::SignatureOutsideParameter {
                    position: SignaturePosition::SumPayload,
                    ..
                }
            ),
            "{source}: {kind:?}"
        );
        assert_eq!(&source[span.start..span.end], "->", "{source}");
    }
    // a signature's result keeps its own absence alternative
    let parsed = document("g(p: {f: (Real) -> Real | None}) = 1");
    let ItemKind::Function(function) = &parsed.items[0].kind else {
        panic!();
    };
    let Some(ParameterAnnotation::Value(Annotation {
        kind: AnnotationKind::Struct(entries),
        ..
    })) = &function.parameters[0].annotation
    else {
        panic!("{function:?}");
    };
    let AnnotationKind::Signature(signature) = &entries[0].annotation.kind else {
        panic!("{entries:?}");
    };
    assert!(matches!(
        signature.result.kind,
        AnnotationKind::Optional { .. }
    ));
}

/// A one-argument signature in braces keeps an argument that may be absent:
/// the arrow after `| None` makes it the argument's alternative rather than a
/// bar between members.
#[test]
fn a_braced_signature_takes_an_optional_argument() {
    let source = "protocol P = {f: Int|None -> Int, g: (Int|None) -> Int}";
    let parsed = document(source);
    let ItemKind::Protocol(protocol) = &parsed.items[0].kind else {
        panic!("{:?}", parsed.items[0]);
    };
    let AnnotationKind::Struct(entries) = &protocol.annotation.kind else {
        panic!("{protocol:?}");
    };
    for entry in entries {
        let AnnotationKind::Signature(signature) = &entry.annotation.kind else {
            panic!("{entry:?}");
        };
        let [argument] = signature.arguments.as_slice() else {
            panic!("{signature:?}");
        };
        assert!(
            matches!(&argument.kind, AnnotationKind::Optional { value, .. }
                if matches!(&value.kind, AnnotationKind::Named(NameRef::Local(int)) if int.text == "Int")),
            "{argument:?}"
        );
        assert_eq!(&source[argument.span.start..argument.span.end], "Int|None");
        assert!(matches!(
            &signature.result.kind,
            AnnotationKind::Named(NameRef::Local(int)) if int.text == "Int"
        ));
    }
    // the result keeps its own alternative, and a Sum's optional payload its
    let parsed = document("protocol P = {f: Real -> Int|None}\nkind T = {v: Int|None | retry}");
    assert!(matches!(&parsed.items[1].kind, ItemKind::SumKind(sum) if sum.variants.len() == 2));
}

/// Absence is no variant of a braced Sum, with a payload or without, and a
/// struct's entry may still be named `None`.
#[test]
fn a_braced_sum_names_no_variant_none() {
    for source in [
        "kind O = {None: Int | retry}",
        "kind O = {retry | None: Int}",
        "g(o: {ok: Int | None: Real}) = 1",
    ] {
        let (kind, span) = form_error(source);
        assert_eq!(kind, FormDiagnosticKind::AbsenceVariant, "{source}");
        assert_eq!(&source[span.start..span.end], "None", "{source}");
    }
    let parsed = document("kind P = {None: Int}");
    assert!(matches!(
        &parsed.items[0].kind,
        ItemKind::Struct(fields) if fields.entries[0].name.text == "None"
    ));
}

/// The source text a span covers.
fn spelled(source: &str, span: Span) -> &str {
    &source[span.start..span.end]
}

fn step_match(document: &Document) -> (&[Local], &StepMatch) {
    let [Item {
        kind:
            ItemKind::Step(Step {
                body: StepBody::Match { locals, decision },
                ..
            }),
        ..
    }] = document.items.as_slice()
    else {
        panic!("expected one step match: {:?}", document.items);
    };
    (locals, decision)
}

#[test]
fn a_step_match_keeps_its_arms_writes_and_commands_located() {
    // the work item's scalar outcome, as written there
    let source = "step {\n    match advance(n, cfl) {\n        ok(value) {\n            n <- value\n            stamp <- n\n        }\n        retry {\n            :set cfl = 1\n        }\n    }\n}\n";
    let parsed = document(source);
    let ItemKind::Step(step) = &parsed.items[0].kind else {
        panic!()
    };
    assert!(spelled(source, step.body_span).starts_with("{\n    match"));
    let (locals, decision) = step_match(&parsed);
    assert!(locals.is_empty());
    assert_eq!(
        spelled(source, decision.span),
        &source[11..source.len() - 3]
    );
    assert!(spelled(source, decision.span).starts_with("match advance(n, cfl)"));
    assert_eq!(spelled(source, decision.scrutinee.span), "advance(n, cfl)");
    assert!(decision.otherwise.is_none());
    let [ok, retry] = decision.arms.as_slice() else {
        panic!("{:?}", decision.arms)
    };
    assert_eq!(ok.variant.text, "ok");
    assert!(matches!(
        &ok.payload,
        Some(Pattern { kind: PatternKind::Name(name), .. }) if name.text == "value"
    ));
    assert!(spelled(source, ok.span).starts_with("ok(value) {"));
    assert!(spelled(source, ok.body_span).starts_with('{'));
    let [StepAction::Write(first), StepAction::Write(second)] = ok.actions.as_slice() else {
        panic!("{:?}", ok.actions)
    };
    assert_eq!(spelled(source, first.span), "n <- value");
    assert_eq!(first.target.text, "n");
    assert_eq!(spelled(source, second.span), "stamp <- n");
    assert_eq!(retry.variant.text, "retry");
    assert!(retry.payload.is_none());
    let [StepAction::Command(command)] = retry.actions.as_slice() else {
        panic!("{:?}", retry.actions)
    };
    assert_eq!(spelled(source, command.span), ":set cfl = 1");
    assert_eq!(command.name.text, "set");
    assert_eq!(spelled(source, command.name.span), "set");
    let Some(CommandArgument::Assign {
        parameter,
        value,
        span,
    }) = &command.argument
    else {
        panic!("{:?}", command.argument)
    };
    assert_eq!(spelled(source, *span), "cfl = 1");
    assert_eq!(parameter.text, "cfl");
    assert_eq!(spelled(source, value.span), "1");
    assert_expr_spans(source, &decision.scrutinee);

    // the work item's Array outcome
    let source = "step {\n    match advance(u, delta) {\n        success(next_u) { u <- next_u }\n        retry { :set delta = 1 }\n    }\n}\n";
    let parsed = document(source);
    let (_, decision) = step_match(&parsed);
    let [success, retry] = decision.arms.as_slice() else {
        panic!()
    };
    assert!(
        matches!(success.actions.as_slice(), [StepAction::Write(write)] if write.target.text == "u")
    );
    assert!(matches!(
        retry.actions.as_slice(),
        [StepAction::Command(Command {
            argument: Some(CommandArgument::Assign { parameter, .. }),
            ..
        })] if parameter.text == "delta"
    ));
}

#[test]
fn a_mixed_step_arm_keeps_each_action_for_analysis_to_refuse() {
    // the work item's invalid arm: Syntax keeps both, in order and located
    let source = "step {\n    match advance(n, cfl) {\n        ok(value) { n <- value }\n        retry {\n            n <- 0\n            :set cfl = 1\n        }\n    }\n}\n";
    let parsed = document(source);
    let (_, decision) = step_match(&parsed);
    let [StepAction::Write(write), StepAction::Command(command)] =
        decision.arms[1].actions.as_slice()
    else {
        panic!("{:?}", decision.arms[1].actions)
    };
    assert_eq!(spelled(source, write.span), "n <- 0");
    assert_eq!(spelled(source, command.span), ":set cfl = 1");
}

#[test]
fn a_step_match_takes_locals_payload_components_else_and_bare_commands() {
    let source = "step {\n  dt := cfl * 2\n  [a, b] := pair\n  match advance(u, dt) {\n    ok(x: p, y: q) {\n      w := p + q\n      u <- w\n    }\n    halt { :exit }\n    else {\n      :set cfl = -0.5\n      :exit\n    }\n  }\n}\n";
    let parsed = document(source);
    let (locals, decision) = step_match(&parsed);
    assert_eq!(locals.len(), 2);
    assert_eq!(spelled(source, locals[0].span), "dt := cfl * 2");
    let ok = &decision.arms[0];
    let Some(Pattern {
        kind: PatternKind::Components(components),
        span,
    }) = &ok.payload
    else {
        panic!("{:?}", ok.payload)
    };
    assert_eq!(components.len(), 2);
    assert_eq!(spelled(source, *span), "x: p, y: q");
    assert!(matches!(
        ok.actions.as_slice(),
        [StepAction::Local(_), StepAction::Write(_)]
    ));
    assert!(matches!(
        decision.arms[1].actions.as_slice(),
        [StepAction::Command(Command { argument: None, .. })]
    ));
    let otherwise = decision.otherwise.as_ref().unwrap();
    assert!(spelled(source, otherwise.span).starts_with("else {"));
    let [StepAction::Command(set), StepAction::Command(exit)] = otherwise.actions.as_slice() else {
        panic!("{:?}", otherwise.actions)
    };
    assert_eq!(spelled(source, set.span), ":set cfl = -0.5");
    assert_eq!(spelled(source, exit.span), ":exit");
    assert_eq!(exit.name.text, "exit");
}

fn step_if(document: &Document) -> (&[Local], &[StepIfArm], &StepElse) {
    let [Item {
        kind:
            ItemKind::Step(Step {
                body:
                    StepBody::If {
                        locals,
                        branches,
                        otherwise,
                    },
                ..
            }),
        ..
    }] = document.items.as_slice()
    else {
        panic!("expected one step if: {:?}", document.items);
    };
    (locals, branches, otherwise)
}

#[test]
fn a_step_if_keeps_its_branches_in_source_order_and_its_else() {
    let source = "step {\n  dt := cfl * 2\n  if done(u) {\n    :exit\n  } else if stalled(u, dt) {\n    :set cfl = 0.5\n  }\n  else {\n    w := advance(u, dt)\n    u <- w\n  }\n}\n";
    let parsed = document(source);
    let (locals, branches, otherwise) = step_if(&parsed);
    let [local] = locals else {
        panic!("{locals:?}")
    };
    assert_eq!(spelled(source, local.span), "dt := cfl * 2");
    let [done, stalled] = branches else {
        panic!("{branches:?}")
    };
    assert_eq!(spelled(source, done.condition.span), "done(u)");
    assert_eq!(spelled(source, done.span), "if done(u) {\n    :exit\n  }");
    assert_eq!(spelled(source, done.body_span), "{\n    :exit\n  }");
    assert!(matches!(
        done.actions.as_slice(),
        [StepAction::Command(Command { argument: None, name, .. })] if name.text == "exit"
    ));
    // an `else if` branch runs from its `else`
    assert_eq!(spelled(source, stalled.condition.span), "stalled(u, dt)");
    assert_eq!(
        spelled(source, stalled.span),
        "else if stalled(u, dt) {\n    :set cfl = 0.5\n  }"
    );
    let [StepAction::Command(set)] = stalled.actions.as_slice() else {
        panic!("{:?}", stalled.actions)
    };
    assert_eq!(spelled(source, set.span), ":set cfl = 0.5");
    // an `else` opening its own line runs from the word, not the newline
    assert_eq!(
        spelled(source, otherwise.span),
        "else {\n    w := advance(u, dt)\n    u <- w\n  }"
    );
    assert!(spelled(source, otherwise.body_span).starts_with('{'));
    assert!(matches!(
        otherwise.actions.as_slice(),
        [StepAction::Local(_), StepAction::Write(write)] if write.target.text == "u"
    ));
    for branch in branches {
        assert_expr_spans(source, &branch.condition);
    }
}

#[test]
fn a_step_if_with_one_branch_keeps_mixed_actions_for_analysis() {
    let source = "step { if c > 0 { u <- 1\n :exit } else {} }";
    let parsed = document(source);
    let (locals, branches, otherwise) = step_if(&parsed);
    assert!(locals.is_empty());
    let [branch] = branches else {
        panic!("{branches:?}")
    };
    assert_eq!(spelled(source, branch.condition.span), "c > 0");
    assert!(matches!(
        branch.actions.as_slice(),
        [StepAction::Write(_), StepAction::Command(_)]
    ));
    assert!(otherwise.actions.is_empty());
    assert_eq!(spelled(source, otherwise.span), "else {}");
}

#[test]
fn an_if_value_in_a_step_stays_an_expression() {
    let source = "step {\n  x := if c { 1 } else { 2 }\n  if x > 0 { u <- if d { x } else { 0 } } else { :exit }\n}\n";
    let parsed = document(source);
    let (locals, branches, _) = step_if(&parsed);
    assert!(matches!(&locals[0].value.kind, ExprKind::If { .. }));
    let [StepAction::Write(write)] = branches[0].actions.as_slice() else {
        panic!("{:?}", branches[0].actions)
    };
    assert!(matches!(&write.value.kind, ExprKind::If { .. }));
    let parsed = document("step { u <- if c { 1 } else { 2 } }");
    let ItemKind::Step(Step {
        body: StepBody::Writes(writes),
        ..
    }) = &parsed.items[0].kind
    else {
        panic!("{:?}", parsed.items[0])
    };
    assert!(matches!(&writes[0].value.kind, ExprKind::If { .. }));
}

#[test]
fn an_unconditional_step_and_a_pure_match_keep_their_forms() {
    let source = "step {\n  u <- match o { a(x) { x }, b { 0 } }\n  v <- u\n}\n";
    let parsed = document(source);
    let ItemKind::Step(Step {
        body: StepBody::Writes(writes),
        ..
    }) = &parsed.items[0].kind
    else {
        panic!("{:?}", parsed.items[0])
    };
    assert_eq!(writes.len(), 2);
    assert!(matches!(&writes[0].value.kind, ExprKind::Match(_)));
    let parsed = document("step {}");
    assert!(matches!(
        &parsed.items[0].kind,
        ItemKind::Step(Step { body: StepBody::Writes(writes), .. }) if writes.is_empty()
    ));
    // a configured value in a step arm stands in parentheses, and one
    // opening a line under a plain write continues it
    let source = "step { match o { a(x) { u <- (f(x) : fast) }, b { :exit } } }\nstep { u <- f(u)\n  : fast }\n";
    let parsed = document(source);
    let ItemKind::Step(Step {
        body: StepBody::Writes(writes),
        ..
    }) = &parsed.items[1].kind
    else {
        panic!()
    };
    assert!(matches!(&writes[0].value.kind, ExprKind::Configure { .. }));
}

#[test]
fn a_step_body_refuses_items_outside_its_forms() {
    for (source, found) in [
        // a local among plain writes
        ("step {\n  x := 1\n  u <- x\n}", "x := 1"),
        // a write beside the step match
        ("step {\n  u <- 1\n  match o { a { u <- 2 } }\n}", "u <- 1"),
        // anything after the match
        ("step {\n  match o { a { u <- 2 } }\n  x := 1\n}", "x := 1"),
        (
            "step {\n  match o { a { u <- 2 } }\n  match o { a { u <- 3 } }\n}",
            "match o { a { u <- 3 } }",
        ),
        // a write beside a step `if`, and anything after it
        (
            "step {\n  u <- 1\n  if c { u <- 2 } else { :exit }\n}",
            "u <- 1",
        ),
        (
            "step {\n  if c { u <- 2 } else { :exit }\n  x := 1\n}",
            "x := 1",
        ),
        (
            "step {\n  if c { u <- 2 } else { :exit }\n  match o { a { u <- 3 } }\n}",
            "match o { a { u <- 3 } }",
        ),
    ] {
        let errors = ast::parse_document(source).unwrap_err();
        let [Error::Form(FormDiagnostic {
            kind: FormDiagnosticKind::UnsupportedConstruct { .. },
            span,
        })] = errors.as_slice()
        else {
            panic!("{source:?}: {errors:?}")
        };
        assert_eq!(spelled(source, *span), found, "{source:?}");
    }
    // a command outside a step arm, and a value standing as a step arm's
    // action, are not the grammar's
    assert!(matches!(
        ast::parse_expression(":set c = 1").unwrap_err().as_slice(),
        [Error::Grammar(_)]
    ));
    for source in [
        "step { :set c = 1 }",
        "step { match o { a { 1 } } }",
        "f(x) = { :exit\n x }",
        "step { match o { a { :set c = } } }",
        "step { if c { 1 } else { :exit } }",
        "x = if c { :exit } else { 0 }",
    ] {
        let errors = ast::parse_document(source).unwrap_err();
        assert!(
            matches!(errors.as_slice(), [Error::Grammar(_)]),
            "{source:?}: {errors:?}"
        );
    }
    // the arms' order refusals are a match expression's
    let source = "step { match o { else { :exit }, a { u <- 1 } } }";
    let errors = ast::parse_document(source).unwrap_err();
    assert!(
        matches!(
            errors.as_slice(),
            [Error::Form(FormDiagnostic {
                kind: FormDiagnosticKind::ArmAfterElse { .. },
                ..
            })]
        ),
        "{errors:?}"
    );
}

/// The document's items of one kind, in source order.
fn inits(document: &Document) -> Vec<&Init> {
    document
        .items
        .iter()
        .filter_map(|item| match &item.kind {
            ItemKind::Init(init) => Some(init),
            _ => None,
        })
        .collect()
}

#[test]
fn an_init_block_keeps_its_params_locals_and_writes_in_order() {
    let source = "state cons = 0\ninit {\n    param n = 100\n    param ic: IC = IC(Steady)\n    initial := initial_cons(n, ic)\n    cons <- initial\n}\n";
    let parsed = document(source);
    let [init] = inits(&parsed)[..] else {
        panic!("{:?}", parsed.items)
    };
    assert!(spelled(source, init.body_span).starts_with("{\n    param n"));
    let [InitItem::Param(n), InitItem::Param(ic), InitItem::Local(local), InitItem::Write(write)] =
        init.items.as_slice()
    else {
        panic!("{:?}", init.items)
    };
    assert_eq!(n.kind, BindingKind::Parameter);
    assert!(matches!(&n.pattern.kind, PatternKind::Name(name) if name.text == "n"));
    assert_eq!(spelled(source, n.value.span), "100");
    // the typed initial-condition choice is the existing unit-variant
    // constructor: a named head applied to a bare name stays a call
    assert!(ic.annotation.is_some());
    assert!(matches!(
        &ic.value.kind,
        ExprKind::Call { arguments, .. } if spelled(source, arguments[0].span) == "Steady"
    ));
    assert_eq!(
        spelled(source, local.span),
        "initial := initial_cons(n, ic)"
    );
    assert_eq!(write.target.text, "cons");
    assert_eq!(spelled(source, write.span), "cons <- initial");
    // a payload variant is the constructor with its component
    let parsed = document("init { param ic = IC(Shock: 2.0) }");
    let [InitItem::Param(ic)] = inits(&parsed)[0].items.as_slice() else {
        panic!()
    };
    assert!(matches!(&ic.value.kind, ExprKind::Construct { .. }));
}

#[test]
fn a_run_block_keeps_its_commands_in_order() {
    let source = "run {\n    :zones size(cons)\n    :zones off\n}\n";
    let parsed = document(source);
    let [Item {
        kind: ItemKind::Run(run),
        ..
    }] = parsed.items.as_slice()
    else {
        panic!("{:?}", parsed.items)
    };
    assert!(spelled(source, run.body_span).starts_with('{'));
    let [first, second] = run.commands.as_slice() else {
        panic!("{:?}", run.commands)
    };
    assert_eq!(first.name.text, "zones");
    assert!(matches!(
        &first.argument,
        Some(CommandArgument::Value(value)) if spelled(source, value.span) == "size(cons)"
    ));
    assert!(matches!(
        &second.argument,
        Some(CommandArgument::Value(Expr { kind: ExprKind::Name(name), .. })) if name.text == "off"
    ));
    let parsed = document("run {}");
    assert!(matches!(&parsed.items[0].kind, ItemKind::Run(run) if run.commands.is_empty()));
}

#[test]
fn init_and_run_blocks_refuse_what_they_do_not_hold() {
    // a State is declared at the top level, not constructed in place
    let source = "init {\n    param n = 1\n    state x = n\n}";
    let errors = ast::parse_document(source).unwrap_err();
    let [Error::Form(FormDiagnostic {
        kind: FormDiagnosticKind::UnsupportedConstruct { .. },
        span,
    })] = errors.as_slice()
    else {
        panic!("{errors:?}")
    };
    assert_eq!(spelled(source, *span), "state x = n");
    for source in [
        "init { :exit }",
        "init { 1 + 2 }",
        "run { u <- 1 }",
        "run { x := 1 }",
        "init = 3",
        "run(x) = x",
    ] {
        let errors = ast::parse_document(source).unwrap_err();
        assert!(
            matches!(errors.as_slice(), [Error::Grammar(_), ..]),
            "{source:?}: {errors:?}"
        );
    }
    // that a document holds one init block, analysis states
    let parsed = document("init { param a = 1 }\ninit { param b = 2 }");
    assert_eq!(inits(&parsed).len(), 2);
    // documentation stands before a declaration, not a block
    for source in [
        "\"\"\"Make it.\"\"\"\ninit {}",
        "\"\"\"Run it.\"\"\"\nrun {}",
    ] {
        let errors = ast::parse_document(&format!("x = 1\n{source}")).unwrap_err();
        assert!(
            matches!(
                errors.as_slice(),
                [Error::Form(FormDiagnostic {
                    kind: FormDiagnosticKind::MisplacedDocumentation { .. },
                    ..
                })]
            ),
            "{source:?}: {errors:?}"
        );
    }
}

/// A command is given a parameter and its value, one value or nothing;
/// which commands take which, analysis states.
#[test]
fn a_command_is_given_an_assignment_or_one_value() {
    let source = "step { match o { a { :set c }, b { :zones size(u) + 1\n:exit } } }";
    let parsed = document(source);
    let (_, decision) = step_match(&parsed);
    let [StepAction::Command(set)] = decision.arms[0].actions.as_slice() else {
        panic!("{:?}", decision.arms[0].actions)
    };
    assert!(matches!(
        &set.argument,
        Some(CommandArgument::Value(Expr { kind: ExprKind::Name(name), .. })) if name.text == "c"
    ));
    let [StepAction::Command(zones), StepAction::Command(exit)] =
        decision.arms[1].actions.as_slice()
    else {
        panic!("{:?}", decision.arms[1].actions)
    };
    let Some(CommandArgument::Value(value)) = &zones.argument else {
        panic!("{:?}", zones.argument)
    };
    assert_eq!(spelled(source, value.span), "size(u) + 1");
    assert_eq!(spelled(source, zones.span), ":zones size(u) + 1");
    assert_expr_spans(source, value);
    assert!(exit.argument.is_none());
}

#[test]
fn command_words_are_ordinary_names() {
    let parsed =
        document("set = 1\nexit(x) = x\nstep { match o { a { :exit }, b { :set exit = set } } }\n");
    assert!(matches!(&parsed.items[0].kind, ItemKind::Binding(_)));
    let ItemKind::Step(Step {
        body: StepBody::Match { decision, .. },
        ..
    }) = &parsed.items[2].kind
    else {
        panic!()
    };
    let [StepAction::Command(command)] = decision.arms[1].actions.as_slice() else {
        panic!()
    };
    assert!(matches!(
        &command.argument,
        Some(CommandArgument::Assign { parameter, .. }) if parameter.text == "exit"
    ));
}
