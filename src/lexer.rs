//! Reserved words shared by the grammar and lexical tooling.

pub const PARAM: &str = "param";
pub const PERIODIC: &str = "periodic";

pub static KEYWORDS: [&str; 29] = [
    "use", "module", PARAM, "state", "fiber", "kind", "protocol", "fn", "step", "run", "fold",
    "reduce", "for", "each", "in", "while", "but", "of", "if", "else", "match", "texture", "and",
    "or", "not", "true", "false", "none", PERIODIC,
];
