//! Reserved words shared by the grammar and lexical tooling.

pub const NAMESPACE: &str = "namespace";
pub const PARAM: &str = "param";
pub const PERIODIC: &str = "periodic";

pub static KEYWORDS: [&str; 32] = [
    "use", "as", NAMESPACE, PARAM, "state", "fiber", "kind", "protocol", "fn", "step", "run",
    "fold", "reduce", "for", "each", "in", "while", "with", "but", "of", "tap", "if", "else",
    "match", "texture", "and", "or", "not", "true", "false", "none", PERIODIC,
];
