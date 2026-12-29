use cartan_syntax::ast::{self, BinaryOperator, BodyItem, Error, ExprKind, FormDiagnosticKind};
use cartan_syntax::format::{format_document, FormatError};

fn formats(source: &str, expected: &str) {
    let formatted = format_document(source).unwrap();
    assert_eq!(formatted, expected);
    assert_eq!(format_document(&formatted).unwrap(), formatted);
    ast::parse_document(&formatted).unwrap();
}

#[test]
fn a_screen_indents_its_handler_and_keeps_call_syntax() {
    formats(
        "screen{size}{\nwindow{\ninitial:[960,540]\naspect:[16,9]\n}\nsize\n}",
        "screen { size } {\n    window {\n        initial: [960, 540]\n        aspect: [16, 9]\n    }\n    size\n}",
    );
    formats(
        "screen{size:[w,h],time:t}{\nstate x:Bool=false\nhandle e{\nd=delta(e)\nx<-d< -1\n}\nstep every 1/60 while x{x<-false}\nhandle(w,h,x,t)\n}",
        "screen { size: [w, h], time: t } {\n    state x: Bool = false\n    handle e {\n        d = delta(e)\n        x <- d < -1\n    }\n    step every 1 / 60 while x { x <- false }\n    handle(w, h, x, t)\n}",
    );
}

#[test]
fn formats_a_function_expression_inside_an_equation() {
    formats(
        "scale(gain:Real)=fn (x :Real){gain*x}",
        "scale(gain: Real) = fn(x: Real) { gain * x }",
    );
    formats(
        "y={\ng( a:Int , b )=a*b\ng(1,2)\n}",
        "y = {\n    g(a: Int, b) = a * b\n    g(1, 2)\n}",
    );
}

#[test]
fn declarations_annotations_and_tuples() {
    formats(
        "\tparam n : Int= 3  \nstate count :Int=0\npair :[ Int,Real ]=[n,1.0]\n",
        "param n: Int = 3\nstate count: Int = 0\npair: [Int, Real] = [n, 1.0]\n",
    );
}

#[test]
fn formats_step_writes_and_preserves_their_comments() {
    formats(
        "step{# swap\n  a<-b,b<-a # together\n }",
        "step { # swap\n    a <- b, b <- a # together\n}",
    );
}

#[test]
fn a_function_body_preserves_leading_and_trailing_comments() {
    formats(
        "# heading\nf ( x :Int )={# open\n\t# before the local\n x2=g( x,2 )   # local\n   x2\n }",
        "# heading\nf(x: Int) = { # open\n    # before the local\n    x2 = g(x, 2) # local\n    x2\n}",
    );
}

#[test]
fn a_comprehension_preserves_calls_indices_and_operator_binding() {
    let source = "a=for i in .. 0 .. n {\n    - f( x[ i ],i+1 ) ^2\n  }";
    let expected = "a = for i in ..0..n {\n    -f(x[i], i + 1)^2\n}";
    formats(source, expected);
    for text in [source, expected] {
        let document = ast::parse_document(text).unwrap();
        let ast::ItemKind::Binding(binding) = &document.items[0].kind else {
            panic!("expected a binding");
        };
        let ExprKind::For(comprehension) = &binding.value.kind else {
            panic!("expected a comprehension");
        };
        let ExprKind::Body(body) = &comprehension.body.kind else {
            panic!("expected a braced body");
        };
        let [BodyItem::Result(result)] = body.items.as_slice() else {
            panic!("expected one result");
        };
        let ExprKind::Unary {
            operator: ast::UnaryOperator::Negate,
            operand,
        } = &result.kind
        else {
            panic!("expected negation of the power");
        };
        let ExprKind::Binary {
            operator: BinaryOperator::Power,
            left,
            right,
        } = &operand.kind
        else {
            panic!("expected a power");
        };
        assert!(matches!(&right.kind, ExprKind::Number(n) if n == "2"));
        assert!(matches!(&left.kind, ExprKind::Call { arguments, .. }
            if matches!(&arguments[0].kind, ExprKind::Index { .. })
            && matches!(&arguments[1].kind, ExprKind::Binary { operator: BinaryOperator::Add, .. })));
    }
}

#[test]
fn leaves_strings_and_line_breaks_intact() {
    formats(
        "a=\"é  # \\t\"\nb=\"\"\"  a\n\t  b\n   \"\"\"\nc=f\" {{ { 1+ 2 } }} \"\nx=1\n\t+   2",
        "a = \"é  # \\t\"\nb = \"\"\"  a\n\t  b\n   \"\"\"\nc = f\" {{ { 1+ 2 } }} \"\nx = 1\n    + 2",
    );
    formats("  x=1\r\n\ty=2\r\n", "x = 1\r\ny = 2\r\n");
}

#[test]
fn reports_grammar_and_source_form_failures() {
    let source = "x=f(1";
    let Err(FormatError::Syntax(errors)) = format_document(source) else {
        panic!("expected an incomplete-call diagnostic");
    };
    assert!(matches!(errors.as_slice(), [Error::Grammar(error)] if error.incomplete));
    assert_eq!(source, "x=f(1");

    let Err(FormatError::Syntax(errors)) = format_document("x=a<b<c") else {
        panic!("expected a comparison-chain diagnostic");
    };
    assert!(
        matches!(errors.as_slice(), [Error::Form(error)] if error.kind == FormDiagnosticKind::ComparisonChain)
    );
}

#[test]
fn function_separation_preserves_comment_attachment() {
    formats(
        "f(x)=x\n\"\"\"The next function.\"\"\"\ng(x)=x",
        "f(x) = x\n\n\"\"\"The next function.\"\"\"\ng(x) = x",
    );
    formats(
        "f(x)=x\ng(x)=x\n\n\n\nh(x)=x\n",
        "f(x) = x\n\ng(x) = x\n\nh(x) = x\n",
    );
    formats(
        "f(x)=x # tail\n# next function\ng(x)=x\n",
        "f(x) = x # tail\n\n# next function\ng(x) = x\n",
    );
    formats("f(x)=x\r\n \r\n\r\ng(x)=x", "f(x) = x\r\n\r\ng(x) = x");
    formats("f(x)=x\nx=2\ng(x)=x", "f(x) = x\nx = 2\ng(x) = x");
}

#[test]
fn braced_branches_and_arms_keep_their_lines() {
    formats(
        "x=if c{a}else if d{b}else{c}+1",
        "x = if c { a } else if d { b } else { c } + 1",
    );
    formats(
        "x=if c{\ny=1\n  y\n}else{\n0\n}",
        "x = if c {\n    y = 1\n    y\n} else {\n    0\n}",
    );
    formats(
        "y=match s{\n A (x){x}\nB{1},\n    else {0}\n}",
        "y = match s {\n    A(x) { x }\n    B { 1 },\n    else { 0 }\n}",
    );
}

#[test]
fn a_payload_kind_head_formats_as_an_annotation() {
    formats(
        "y=match s{(x:Array<Real,2>){x},(_:None){0}}",
        "y = match s { (x: Array<Real, 2>) { x }, (_: None) { 0 } }",
    );
}

#[test]
fn a_step_match_keeps_its_arms_commands_and_lines() {
    // the work item's scalar outcome is already formatted
    let scalar = "step {\n    match advance(n, cfl) {\n        ok(value) {\n            n <- value\n            stamp <- n\n        }\n        retry {\n            cfl <- 1\n        }\n    }\n}\n";
    formats(scalar, scalar);
    formats(
        "step{zones{size( u )}\nmatch o{ok (v){n<-v},retry{:zones size(u)+1\n:exit}}}",
        "step { zones { size(u) }\n    match o { ok(v) { n <- v }, retry { :zones size(u) + 1\n        :exit } } }",
    );
    formats(
        "step {\ndt=cfl*2\nmatch f(u,dt){\nok({x:p}){u<-p}\nelse {:exit}\n}\n}",
        "step {\n    dt = cfl * 2\n    match f(u, dt) {\n        ok({ x: p }) { u <- p }\n        else { :exit }\n    }\n}",
    );
}

#[test]
fn a_step_if_keeps_its_branches_and_its_else_lines() {
    let written = "step {\n    if done(u) {\n        :exit\n    } else if stalled(u) {\n        cfl <- 0.5\n    } else {\n        u <- advance(u)\n    }\n}\n";
    formats(written, written);
    formats(
        "step{if done(u){:exit}else if stalled(u){cfl<-0.5}else{u<-advance(u)}}",
        "step { if done(u) { :exit } else if stalled(u) { cfl <- 0.5 } else { u <- advance(u) } }",
    );
    // an `else` opening a line stands under an `if` that begins its line
    formats(
        "step {\n  dt=cfl*2\n  if done(u) { :exit }\n      else if stalled(u,dt) { cfl<-0.5 }\n  else {\nw=advance(u,dt)\nu<-w\n}\n}\n",
        "step {\n    dt = cfl * 2\n    if done(u) { :exit }\n    else if stalled(u, dt) { cfl <- 0.5 }\n    else {\n        w = advance(u, dt)\n        u <- w\n    }\n}\n",
    );
}

#[test]
fn a_state_initializer_block_formats_as_a_body_does() {
    formats(
        "state cons:Array<Real,1>={\nm=2*n\nfor i in 0..m{0.0}\n}\n",
        "state cons: Array<Real, 1> = {\n    m = 2 * n\n    for i in 0..m { 0.0 }\n}\n",
    );
}

#[test]
fn an_else_arm_keeps_its_newline_separator() {
    formats(
        "y=match s{\n elsewhere{1}\nelse{9}\n}",
        "y = match s {\n    elsewhere { 1 }\n    else{ 9 }\n}",
    );
    formats(
        "step{\r\nmatch s{\r\n ok(v){u<-v}\r\n\r\nelse{cfl<-1}\r\n}\r\n}\r\n",
        "step {\r\n    match s {\r\n        ok(v) { u <- v }\r\n\r\n        else{ cfl <- 1 }\r\n    }\r\n}\r\n",
    );
}

#[test]
fn an_else_arm_gets_brace_spacing_where_it_preserves_the_parse() {
    formats(
        "y=match s{\n a{1},\nelse{9}\n}",
        "y = match s {\n    a { 1 },\n    else { 9 }\n}",
    );
    formats("y=match s{\nelse{9}\n}", "y = match s {\n    else { 9 }\n}");
    formats(
        "y=match s{\n a{1}\n# next\nelse{9}\n}",
        "y = match s {\n    a { 1 }\n    # next\n    else { 9 }\n}",
    );
    formats(
        "y=match s{a{1}else{9}}",
        "y = match s { a { 1 } else { 9 } }",
    );
    assert!(matches!(
        format_document("y = if c { 1 }\nelse{ 9 }\n"),
        Err(FormatError::Syntax(_))
    ));
}

#[test]
fn a_sum_written_one_term_to_a_line_keeps_its_operator_lines_together() {
    // ragged input, the first term on its own line: the operator lines
    // stand one level past it
    formats(
        "laplacian(u: Array<Real, 2>, i: Int, j: Int) =\n  u[i - 1, j + 0]\n     + u[i + 1, j + 0]\n + u[i + 0, j - 1]\n        + u[i + 0, j + 1]\n   - u[i + 0, j + 0] * 4\n",
        "laplacian(u: Array<Real, 2>, i: Int, j: Int) =\n    u[i - 1, j + 0]\n        + u[i + 1, j + 0]\n        + u[i + 0, j - 1]\n        + u[i + 0, j + 1]\n        - u[i + 0, j + 0] * 4\n",
    );
    // every term signed, after a line ending in spaces
    formats(
        "f(u: Real, v: Real) = \n   + u\n   - v\n",
        "f(u: Real, v: Real) =\n    + u\n    - v\n",
    );
    // a leading `+` on the first term
    formats(
        "laplacian(u: Array<Real, 2>, i: Int, j: Int) =\n+ u[i - 1, j + 0]\n  + u[i + 1, j + 0]\n- u[i + 0, j + 0] * 4\n",
        "laplacian(u: Array<Real, 2>, i: Int, j: Int) =\n    + u[i - 1, j + 0]\n    + u[i + 1, j + 0]\n    - u[i + 0, j + 0] * 4\n",
    );
    // a bracket opened on a continued line, and comments at line ends
    formats(
        "s(a: Real, b: Real) =\n  f(a) # first\n  + g(\n  a,\n  b\n  )\n  - h(a) # last\n",
        "s(a: Real, b: Real) =\n    f(a) # first\n        + g(\n            a,\n            b\n        )\n        - h(a) # last\n",
    );
    // an operator that ends its own line puts its operand one level past it
    formats(
        "s(a: Real, b: Real) =\n  a\n  +\n  # why\n  b\n  - a\n",
        "s(a: Real, b: Real) =\n    a\n        +\n            # why\n            b\n        - a\n",
    );
    // a leading sign on the first term inside braces
    formats(
        "g(u: Real, v: Real) = {\n  +u\n     - v\n}\n",
        "g(u: Real, v: Real) = {\n    + u\n    - v\n}\n",
    );
}

#[test]
fn a_long_condition_is_a_local_one_operand_to_a_line() {
    formats(
        "f(a: Bool, b: Bool, c: Bool) = {\n  alive =\n a\n or b\n  or c\n  alive\n}\n",
        "f(a: Bool, b: Bool, c: Bool) = {\n    alive =\n        a\n            or b\n            or c\n    alive\n}\n",
    );
    formats(
        "f(a: Bool, b: Bool) = {\n  alive = a\n     and b\n  alive\n}\n",
        "f(a: Bool, b: Bool) = {\n    alive = a\n        and b\n    alive\n}\n",
    );
}

#[test]
fn a_sign_against_its_operand_begins_an_item() {
    formats("v = [1\n -2\n 3]\n", "v = [1\n    -2\n    3]\n");
    formats(
        "f(y: Real) = {\n  x = 1\n  -y\n}\n",
        "f(y: Real) = {\n    x = 1\n    -y\n}\n",
    );
}

#[test]
fn a_line_continues_after_an_unfinished_one() {
    formats(
        "x =\n1\ny = {\n z =\n 2\n z\n}\nstep {\n a <-\n  b\n}\nw = 1 +\n2\n",
        "x =\n    1\ny = {\n    z =\n        2\n    z\n}\nstep {\n    a <-\n        b\n}\nw = 1 +\n    2\n",
    );
}

#[test]
fn else_opening_a_line_stands_under_an_if_that_begins_one() {
    // after an `if` within a line, one level past that line
    formats(
        "x = if a { 1 }\n  else { 2 }\n",
        "x = if a { 1 }\n    else { 2 }\n",
    );
    formats(
        "long_name = if a { 1 }\n else { 2 }\n",
        "long_name = if a { 1 }\n    else { 2 }\n",
    );
    formats(
        "f(x: Real) =\n  if x > 0 { x }\n      else if x < 0 { -x }\n  else { 0 }\n",
        "f(x: Real) =\n    if x > 0 { x }\n    else if x < 0 { -x }\n    else { 0 }\n",
    );
    formats(
        "y = match s {\n A(x) { x }\n else { 0 }\n}\nz = match s {\n A(x) { x },\n else { 0 }\n}\n",
        "y = match s {\n    A(x) { x }\n    else { 0 }\n}\nz = match s {\n    A(x) { x },\n    else { 0 }\n}\n",
    );
}

#[test]
fn adjacent_declarations_take_one_space_each() {
    // nothing is padded to line up with another line
    formats(
        "aa = 1\nb    = 2\nc: Int = 3\nparam n     = 1\nparam count = 2\n",
        "aa = 1\nb = 2\nc: Int = 3\nparam n = 1\nparam count = 2\n",
    );
    let written = "f(u: Conserved) = {\n    Conserved(rho, mom, nrg) = u\n    vel = mom / rho\n    p = 1\n    vel\n}\n";
    formats(written, written);
}

#[test]
fn types_and_powers_print_tight() {
    formats(
        "state u: Array < Real , 2 > | None = none\nx = a ^ 2\n",
        "state u: Array<Real, 2>|None = none\nx = a^2\n",
    );
}

#[test]
fn a_merge_prints_spaced_and_a_bar_opening_a_line_continues_it() {
    formats("m=a|b|c\n", "m = a | b | c\n");
    formats("p = (x: a|b, y: c)\n", "p = (x: a | b, y: c)\n");
    // an annotation's alternative stays tight beside a spaced merge
    formats("x:Real | None = a|b\n", "x: Real|None = a | b\n");
    // a bar opening a line stands with the merge's other operator lines
    formats(
        "m = settings\n  |{tolerance:1.0e-6}\n      | overrides but {x:1.0}\n",
        "m = settings\n    | { tolerance: 1.0e-6 }\n    | overrides but { x: 1.0 }\n",
    );
    formats(
        "m =\n  settings\n  | defaults\n     | {a: 1}\n",
        "m =\n    settings\n        | defaults\n        | { a: 1 }\n",
    );
    // a sum's variants written one to a line
    formats(
        "fiber Shape = (\n  Circle: Real\n  | Square\n)\n",
        "fiber Shape = (\n    Circle: Real\n    | Square\n)\n",
    );
}

#[test]
fn an_applied_expression_keeps_its_argument_paren_against_the_head() {
    formats(
        "y=( if n>0 {f} else {g} )( x,2.0 )\n",
        "y = (if n > 0 { f } else { g })(x, 2.0)\n",
    );
    formats("y = (f)(x)[0]+1.0\n", "y = (f)(x)[0] + 1.0\n");
    formats("y=scale( 2.0 )( x )\n", "y = scale(2.0)(x)\n");
}

#[test]
fn a_continued_chain_keeps_crlf() {
    formats(
        "s(a: Real, b: Real) =\r\n  a\r\n   + b\r\n  - a\r\n",
        "s(a: Real, b: Real) =\r\n    a\r\n        + b\r\n        - a\r\n",
    );
}

#[test]
fn formats_a_protocol_declaration_and_a_literal_protocol_annotation() {
    formats(
        "protocol   K=Real->Real\nprotocol R=( Cons,Cons )->Cons\n",
        "protocol K = Real -> Real\nprotocol R = (Cons, Cons) -> Cons\n",
    );
    formats(
        "protocol Physics = {\n  pressure: Cons -> Real,\n  flux: (Cons, Cons, Real, Real) -> Flux,\n}\n",
        "protocol Physics = {\n    pressure: Cons -> Real,\n    flux: (Cons, Cons, Real, Real) -> Flux,\n}\n",
    );
    formats(
        "face(p:{pressure:Cons->Real,gamma:Real}, l:Cons) = p::pressure(l)\n",
        "face(p: { pressure: Cons -> Real, gamma: Real }, l: Cons) = p::pressure(l)\n",
    );
}

#[test]
fn formats_kind_declarations_and_struct_as_a_name() {
    formats(
        "kind Pair={x:Int,y:Int}\n",
        "kind Pair = { x: Int, y: Int }\n",
    );
    formats(
        "kind Outcome={ok:Int|retry}\n",
        "kind Outcome = { ok: Int | retry }\n",
    );
    formats("struct=3\nmain=struct\n", "struct = 3\nmain = struct\n");
    formats(
        "o:{ok:Int|retry}=Outcome(retry)\n",
        "o: { ok: Int | retry } = Outcome(retry)\n",
    );
    // the bar of an absence alternative is a type's, written tight; a bar
    // between variants is spaced
    formats(
        "kind P = {y: Real | None, n: Int}\n",
        "kind P = { y: Real|None, n: Int }\n",
    );
    formats(
        "kind O = {ok: Int | None | retry}\n",
        "kind O = { ok: Int|None | retry }\n",
    );
    formats(
        "protocol P = {f: Int | None -> Int}\n",
        "protocol P = { f: Int|None -> Int }\n",
    );
    formats(
        "kind O = {\n  ok: Int\n  | retry\n}\n",
        "kind O = {\n    ok: Int\n    | retry\n}\n",
    );
}

#[test]
fn an_operator_alone_on_its_line_keeps_the_parse_whatever_follows_it() {
    let laid = "x = 1\n    +\n        2\ny = a\n    but\n        { b: 1 }\n";
    for end in ["\n", " \n", "\t \n", "\r\n", " \r\n"] {
        let source = format!("x = 1\n+{end}2\ny = a\nbut{end}{{b: 1}}\n");
        formats(&source.replace("\r", ""), laid);
        let formatted = format_document(&source.replace('\n', "\r\n").replace("\r\r", "\r"));
        assert_eq!(formatted.unwrap(), laid.replace('\n', "\r\n"), "{end:?}");
    }
    formats("x = 1\n*\n2\n", "x = 1\n    *\n        2\n");
    formats("x = 1 \r\n \r\ny = 2\t\r\n", "x = 1\r\n\r\ny = 2\r\n");
}

#[test]
fn a_line_that_an_expression_continues_stands_past_its_first() {
    formats(
        "f(xs) = reduce s = 0\nfor x in xs {\ns + x\n}\n",
        "f(xs) = reduce s = 0\n    for x in xs {\n        s + x\n    }\n",
    );
    formats("f = fn(x)\n{ x }\n", "f = fn(x)\n    { x }\n");
    formats(
        "y = match s {\n A{1} # one\nelse{9}\n}",
        "y = match s {\n    A { 1 } # one\n    else{ 9 }\n}",
    );
}

#[test]
fn names_alone_in_a_struct_and_joined_variants_keep_their_form() {
    formats("s={a,b:1,c}\n", "s = { a, b: 1, c }\n");
    formats(
        "y = match s{\nA|B{1}\n C\n| D{2}\n}\n",
        "y = match s {\n    A | B { 1 }\n    C\n        | D { 2 }\n}\n",
    );
}
