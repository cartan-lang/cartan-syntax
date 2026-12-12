//! The editor packages under `editors/`, printed from the grammar value.
//!
//! [`files`] returns every file of the packages this library can print,
//! by its path from the repository root: the Tree-sitter grammar's
//! source, the Zed extension, the VS Code extension and the Vim,
//! Sublime Text and Emacs definitions. The parser `tree-sitter generate`
//! writes from that source is the one thing this library cannot print;
//! the repository's tests generate it beside these files and hold the
//! committed tree to both.
//!
//! The highlight query's keyword, operator and punctuation lists, the
//! bracket query and the indent query are read off the grammar value.
//! The structural highlights, the outline and the injections are written
//! in `src/queries/` and name the grammar's node types, which the tests
//! check against the generated parser.

use treegram::json::Json;
use treegram::Lexical;

use crate::grammar::{self, grammar};

/// The public repository the packages are published from.
pub const REPOSITORY: &str = "https://github.com/cartan-lang/cartan-syntax";

/// The grammar's directory in the repository, which Zed builds the
/// parser in.
pub const GRAMMAR_PATH: &str = "editors/tree-sitter-cartan";

/// Where Zed fetches the grammar from: a Git repository and a revision
/// of it whose `editors/tree-sitter-cartan` holds the parser.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZedGrammar {
    pub repository: String,
    pub rev: String,
}

const HIGHLIGHTS: &str = include_str!("queries/highlights.scm");
const OUTLINE: &str = include_str!("queries/outline.scm");
const INJECTIONS: &str = include_str!("queries/injections.scm");

/// The Zed language's directory.
const ZED_LANGUAGE: &str = "editors/zed/languages/cartan";

/// Every editor file this library prints, by its path from the
/// repository root, with Zed fetching the grammar from `zed`.
pub fn files(zed: &ZedGrammar) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![
        (format!("{GRAMMAR_PATH}/grammar.js"), grammar::print()),
        (
            format!("{GRAMMAR_PATH}/tree-sitter.json"),
            tree_sitter_json(),
        ),
        (
            format!("{GRAMMAR_PATH}/src/grammar.json"),
            grammar::print_json(),
        ),
        (
            format!("{GRAMMAR_PATH}/src/scanner.c"),
            grammar::print_scanner(),
        ),
        ("editors/zed/extension.toml".into(), zed_manifest(zed)),
        // The Zed registry reads the licence inside the extension's own
        // directory; the repository's licence is its only source.
        (
            "editors/zed/LICENSE".into(),
            include_str!("../LICENSE").into(),
        ),
        (format!("{ZED_LANGUAGE}/config.toml"), zed_config()),
        (format!("{ZED_LANGUAGE}/highlights.scm"), highlights()),
        (format!("{ZED_LANGUAGE}/brackets.scm"), brackets()),
        (format!("{ZED_LANGUAGE}/indents.scm"), indents()),
        (format!("{ZED_LANGUAGE}/injections.scm"), INJECTIONS.into()),
        (format!("{ZED_LANGUAGE}/outline.scm"), OUTLINE.into()),
        ("editors/vscode/package.json".into(), vscode_package()),
        ("editors/vim/syntax/cartan.vim".into(), grammar::print_vim()),
        (
            "editors/vim/ftdetect/cartan.vim".into(),
            grammar::print_vim_ftdetect(),
        ),
        (
            "editors/sublime/cartan.sublime-syntax".into(),
            grammar::print_sublime(),
        ),
        (
            "editors/emacs/cartan-mode.el".into(),
            grammar::print_emacs(version(), &[]),
        ),
    ];
    out.extend(
        vscode_files()
            .into_iter()
            .map(|(path, text, _)| (format!("{VSCODE}/{path}"), text)),
    );
    out.sort();
    out
}

/// The VS Code extension's directory.
const VSCODE: &str = "editors/vscode";

/// The Tree-sitter release the VS Code package builds its parser with and
/// runs it on: the release of the crates that generate and test the
/// parser here, so the WebAssembly parser and its runtime share their ABI.
pub const TREE_SITTER: &str = "0.27.2";

/// The WebAssembly parser the packaging step builds in the VS Code
/// extension's directory from the committed parser source.
const VSCODE_PARSER: &str = "tree-sitter-cartan.wasm";

/// The files of the Tree-sitter runtime the package holds, from the
/// installed dependency: the packager takes only the files its manifest
/// lists, dependencies included.
const VSCODE_RUNTIME: [&str; 4] = [
    "node_modules/web-tree-sitter/package.json",
    "node_modules/web-tree-sitter/LICENSE",
    "node_modules/web-tree-sitter/web-tree-sitter.cjs",
    "node_modules/web-tree-sitter/web-tree-sitter.wasm",
];

/// The files printed into the VS Code extension's directory besides its
/// manifest, by path from it, each with whether the package holds it.
fn vscode_files() -> Vec<(&'static str, String, bool)> {
    vec![
        // The registries read the licence inside the extension's own
        // directory; the repository's licence is its only source.
        ("LICENSE", include_str!("../LICENSE").into(), true),
        (
            "language-configuration.json",
            vscode_language_configuration(),
            true,
        ),
        (
            "syntaxes/cartan.tmLanguage.json",
            grammar::print_textmate(),
            true,
        ),
        // The extension reads the query Zed reads, against the same parser.
        ("queries/highlights.scm", highlights(), true),
        (
            "extension.js",
            include_str!("vscode/extension.js").into(),
            true,
        ),
        // Run before packaging and not shipped.
        ("check.js", include_str!("vscode/check.js").into(), false),
    ]
}

/// The version every editor package carries: the Cartan product release it
/// ships with, which the library's own crate version does not track.
fn version() -> &'static str {
    "0.17.1"
}

fn json(value: Json) -> String {
    let mut out = value.pretty();
    out.push('\n');
    out
}

fn obj(members: Vec<(&str, Json)>) -> Json {
    Json::Obj(
        members
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    )
}

fn strs(items: &[&str]) -> Json {
    Json::Arr(items.iter().map(|s| Json::str(s)).collect())
}

/// The bracket pairs the grammar keeps balanced.
fn bracket_pairs() -> Vec<(String, String)> {
    grammar().brackets.clone()
}

/// The Tree-sitter CLI's configuration of the grammar directory, whose
/// version `tree-sitter generate` writes into the parser.
fn tree_sitter_json() -> String {
    json(obj(vec![
        (
            "$schema",
            Json::str(
                "https://tree-sitter.github.io/tree-sitter/assets/schemas/config.schema.json",
            ),
        ),
        (
            "grammars",
            Json::Arr(vec![obj(vec![
                ("name", Json::str("cartan")),
                ("camelcase", Json::str("Cartan")),
                ("scope", Json::str("source.cartan")),
                ("path", Json::str(".")),
                ("file-types", strs(&["cart"])),
            ])]),
        ),
        (
            "metadata",
            obj(vec![
                ("version", Json::str(version())),
                ("license", Json::str("MIT")),
                (
                    "description",
                    Json::str("Cartan grammar for Tree-sitter, printed by cartan-syntax"),
                ),
                ("links", obj(vec![("repository", Json::str(REPOSITORY))])),
            ]),
        ),
    ]))
}

fn zed_manifest(zed: &ZedGrammar) -> String {
    format!(
        r#"id = "cartan"
name = "Cartan"
description = "Cartan syntax highlighting, brackets, indentation and outline."
version = "{version}"
schema_version = 1
authors = ["Cartan contributors"]
repository = "{REPOSITORY}"

[grammars.cartan]
repository = "{repository}"
rev = "{rev}"
path = "{GRAMMAR_PATH}"
"#,
        version = version(),
        repository = zed.repository,
        rev = zed.rev,
    )
}

fn zed_config() -> String {
    let mut out = String::from(
        r##"name = "Cartan"
grammar = "cartan"
path_suffixes = ["cart"]
code_fence_block_name = "cart"
line_comments = ["# "]
tab_size = 4
brackets = [
"##,
    );
    for (open, close) in bracket_pairs() {
        out.push_str(&format!(
            "  {{ start = \"{open}\", end = \"{close}\", close = true, newline = true }},\n"
        ));
    }
    out.push_str(
        "  { start = \"\\\"\", end = \"\\\"\", close = true, newline = false, not_in = [\"string\", \"comment\"] },\n]\n",
    );
    out
}

/// A query list of anonymous node types, one per line under its capture.
fn listed(names: &[String], capture: &str) -> String {
    let mut out = String::from("[\n");
    for n in names {
        out.push_str(&format!("  {}\n", query_string(n)));
    }
    out.push_str(&format!("] @{capture}\n"));
    out
}

fn query_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The highlights: the keyword, operator and punctuation lists read off
/// the grammar value, then the structural captures of `src/queries/`.
fn highlights() -> String {
    let g = grammar();
    let roster = g.roster();
    let lex = Lexical::of(g, grammar::CONSTANTS);
    let anonymous = |s: &String| roster.anonymous.contains(s);
    let keywords: Vec<String> = lex
        .keywords
        .iter()
        .filter(|k| anonymous(k))
        .cloned()
        .collect();
    let delimiters: Vec<String> = [",", ";"]
        .iter()
        .map(|s| s.to_string())
        .filter(anonymous)
        .collect();
    let mut operators: Vec<String> = lex
        .operators
        .iter()
        .filter(|o| anonymous(o) && !delimiters.contains(o))
        .cloned()
        .collect();
    operators.sort();
    let brackets: Vec<String> = bracket_pairs()
        .into_iter()
        .flat_map(|(open, close)| [open, close])
        .collect();
    let mut out =
        String::from("; Printed by cartan-syntax from the grammar value. Do not edit.\n\n");
    out.push_str(&listed(&keywords, "keyword"));
    out.push('\n');
    out.push_str(&listed(&operators, "operator"));
    out.push('\n');
    out.push_str(&listed(&brackets, "punctuation.bracket"));
    out.push('\n');
    out.push_str(&listed(&delimiters, "punctuation.delimiter"));
    out.push('\n');
    out.push_str(HIGHLIGHTS);
    out
}

/// Each bracket pair the grammar keeps balanced, as Zed's matching pair.
fn brackets() -> String {
    let mut out =
        String::from("; Printed by cartan-syntax from the grammar value. Do not edit.\n\n");
    for (open, close) in bracket_pairs() {
        out.push_str(&format!(
            "({} @open {} @close)\n",
            query_string(&open),
            query_string(&close)
        ));
    }
    out
}

/// Each bracket pair indents what it holds and ends at its closer.
fn indents() -> String {
    let mut out =
        String::from("; Printed by cartan-syntax from the grammar value. Do not edit.\n\n");
    for (open, close) in bracket_pairs() {
        out.push_str(&format!(
            "(_ {} {} @end) @indent\n",
            query_string(&open),
            query_string(&close)
        ));
    }
    out
}

fn vscode_package() -> String {
    json(obj(vec![
        ("name", Json::str("cartan")),
        ("displayName", Json::str("Cartan")),
        (
            "description",
            Json::str("Cartan syntax highlighting from its Tree-sitter grammar, printed by cartan-syntax."),
        ),
        ("version", Json::str(version())),
        ("publisher", Json::str("cartan-lang")),
        ("license", Json::str("MIT")),
        (
            "repository",
            obj(vec![
                ("type", Json::str("git")),
                ("url", Json::str(REPOSITORY)),
            ]),
        ),
        ("engines", obj(vec![("vscode", Json::str("^1.90.0"))])),
        ("main", Json::str("./extension.js")),
        (
            "files",
            Json::Arr(
                vscode_files()
                    .into_iter()
                    .filter(|(_, _, packed)| *packed)
                    .map(|(path, _, _)| Json::str(path))
                    .chain([VSCODE_PARSER].into_iter().chain(VSCODE_RUNTIME).map(Json::str))
                    .collect(),
            ),
        ),
        (
            "scripts",
            obj(vec![(
                "vscode:prepublish",
                Json::str(&format!(
                    "npx --yes tree-sitter-cli@{TREE_SITTER} build --wasm ../{grammar} \
                     -o {VSCODE_PARSER} && node check.js",
                    grammar = GRAMMAR_PATH.trim_start_matches("editors/"),
                )),
            )]),
        ),
        (
            "dependencies",
            obj(vec![("web-tree-sitter", Json::str(TREE_SITTER))]),
        ),
        ("categories", strs(&["Programming Languages"])),
        (
            "contributes",
            obj(vec![
                (
                    "languages",
                    Json::Arr(vec![obj(vec![
                        ("id", Json::str("cartan")),
                        ("aliases", strs(&["Cartan", "cartan"])),
                        ("extensions", strs(&[".cart"])),
                        ("configuration", Json::str("./language-configuration.json")),
                    ])]),
                ),
                (
                    "grammars",
                    Json::Arr(vec![obj(vec![
                        ("language", Json::str("cartan")),
                        ("scopeName", Json::str("source.cartan")),
                        ("path", Json::str("./syntaxes/cartan.tmLanguage.json")),
                    ])]),
                ),
            ]),
        ),
    ]))
}

fn vscode_language_configuration() -> String {
    let pairs = bracket_pairs();
    let pair =
        |(open, close): &(String, String)| Json::Arr(vec![Json::str(open), Json::str(close)]);
    let quote = ("\"".to_string(), "\"".to_string());
    let mut closing: Vec<Json> = pairs
        .iter()
        .map(|(open, close)| obj(vec![("open", Json::str(open)), ("close", Json::str(close))]))
        .collect();
    closing.push(obj(vec![
        ("open", Json::str("\"")),
        ("close", Json::str("\"")),
        ("notIn", strs(&["string", "comment"])),
    ]));
    let mut surrounding: Vec<Json> = pairs.iter().map(pair).collect();
    surrounding.push(pair(&quote));
    json(obj(vec![
        ("comments", obj(vec![("lineComment", Json::str("#"))])),
        ("brackets", Json::Arr(pairs.iter().map(pair).collect())),
        ("autoClosingPairs", Json::Arr(closing)),
        ("surroundingPairs", Json::Arr(surrounding)),
    ]))
}
