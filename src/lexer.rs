//! Reserved words shared by the grammar and lexical tooling.

pub const PARAM: &str = "param";

pub static KEYWORDS: [&str; 25] = [
    "use", "module", PARAM, "state", "fiber", "kind", "protocol", "fn", "step", "reduce", "for",
    "each", "in", "while", "but", "of", "if", "else", "match", "and", "or", "not", "true", "false",
    "none",
];
