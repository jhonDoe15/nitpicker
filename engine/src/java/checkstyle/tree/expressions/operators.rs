pub fn binary(operator: &str) -> Option<&'static str> {
    Some(match operator {
        "+" => "PLUS",
        "-" => "MINUS",
        "*" => "STAR",
        "/" => "DIV",
        "%" => "MOD",
        "<<" => "SL",
        ">>" => "SR",
        ">>>" => "BSR",
        "<" => "LT",
        ">" => "GT",
        "<=" => "LE",
        ">=" => "GE",
        "==" => "EQUAL",
        "!=" => "NOT_EQUAL",
        "&" => "BAND",
        "|" => "BOR",
        "^" => "BXOR",
        "&&" => "LAND",
        "||" => "LOR",
        "=" => "ASSIGN",
        "+=" => "PLUS_ASSIGN",
        "-=" => "MINUS_ASSIGN",
        "*=" => "STAR_ASSIGN",
        "/=" => "DIV_ASSIGN",
        "%=" => "MOD_ASSIGN",
        "<<=" => "SL_ASSIGN",
        ">>=" => "SR_ASSIGN",
        ">>>=" => "BSR_ASSIGN",
        "&=" => "BAND_ASSIGN",
        "|=" => "BOR_ASSIGN",
        "^=" => "BXOR_ASSIGN",
        _ => return None,
    })
}

pub fn unary(operator: &str) -> Option<&'static str> {
    Some(match operator {
        "+" => "UNARY_PLUS",
        "-" => "UNARY_MINUS",
        "!" => "LNOT",
        "~" => "BNOT",
        _ => return None,
    })
}

pub fn word(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "identifier" | "underscore_pattern" => "IDENT",
        "this" => "LITERAL_THIS",
        "super" => "LITERAL_SUPER",
        "true" => "LITERAL_TRUE",
        "false" => "LITERAL_FALSE",
        "null_literal" => "LITERAL_NULL",
        "character_literal" => "CHAR_LITERAL",
        _ => return None,
    })
}

pub fn number(text: &str, is_hexadecimal: bool) -> &'static str {
    match text.as_bytes().last() {
        Some(b'l' | b'L') => "NUM_LONG",
        Some(b'd' | b'D') if !is_hexadecimal => "NUM_DOUBLE",
        _ => "NUM_INT",
    }
}

pub fn floating(text: &str) -> &'static str {
    if text.ends_with(['d', 'D']) {
        "NUM_DOUBLE"
    } else {
        "NUM_FLOAT"
    }
}
