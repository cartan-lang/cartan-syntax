# Working in cartan-syntax

Read README and docs/component.md first. The shared rules are in Cartan's
[AGENTS.md](../cartan/AGENTS.md); this file adds only what is specific to
this repository.

## Scope

- Own Cartan syntax: the grammar, parsing, concrete syntax trees, the source
  AST, spans, structured parse diagnostics, source selection, literals,
  prompt facts and the editor grammars. What the library offers and what it
  leaves to others are in [docs/component.md](docs/component.md).
- A syntax tree describes written constructs; parsing one promises nothing
  downstream. Reject malformed or unsupported syntax explicitly and never
  drop text silently.
- Preserve established Cartan idioms; do not replace function equations or
  `of` projections with other surface syntax for implementation convenience.
- The root package is the library, with no registry dependency by default and
  an optional `serde` feature. `support/treegram` is its grammar engine.
  There is no command-line tool, no diagnostic wording and no Python package.
- Consumers take all Syntax packages in one lock update.
- Never edit `editors/` by hand. `src/editors.rs` prints it, and
  `CARTAN_SYNTAX_BLESS=1 cargo test --test editors` writes it again.
  [editors/README.md](editors/README.md) says how the Zed revision is pinned
  and what to run before publishing editor changes. No editor runs here, so
  editor behavior is untested unless the owner reports observing it.
- Test tree structure, spans and malformed input. Tests assert typed
  diagnostics, never wording.

## Checks

Run before every commit. The editor tests need a system C compiler.

```sh
cargo fmt --check
cargo check --workspace --offline
cargo check --features serde --offline
cargo test --workspace --offline
cargo clippy --workspace --all-targets --offline -- -D warnings
RUSTDOCFLAGS=-Dwarnings cargo doc --workspace --no-deps --offline
uv run --project ../cartan/dev cartdev docs check --root cartan-syntax --strict
git diff --check
node --check editors/tree-sitter-cartan/grammar.js
```

Untracked `editors/zed/grammars/` is Zed's own checkout, and the build
outputs under `editors/vscode/` are ignored.
