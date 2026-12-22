//! Standard base64, as the compiler's JSON-RPC mode sends binary answers.

fn value(symbol: u8) -> Option<u32> {
    match symbol {
        b'A'..=b'Z' => Some(u32::from(symbol - b'A')),
        b'a'..=b'z' => Some(u32::from(symbol - b'a') + 26),
        b'0'..=b'9' => Some(u32::from(symbol - b'0') + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

pub fn decoded(text: &str) -> Result<Vec<u8>, String> {
    let symbols = text.trim_end_matches('=').as_bytes();
    let mut bytes = Vec::with_capacity(symbols.len() * 3 / 4);
    for group in symbols.chunks(4) {
        let mut bits = 0u32;
        for (at, symbol) in group.iter().enumerate() {
            let six = value(*symbol).ok_or_else(|| format!("not base64: {:?}", char::from(*symbol)))?;
            bits |= six << (18 - 6 * at);
        }
        let whole = match group.len() {
            4 => 3,
            3 => 2,
            2 => 1,
            _ => return Err("base64 that ends part way through a byte".to_string()),
        };
        bytes.extend_from_slice(&bits.to_be_bytes()[1..=whole]);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::decoded;

    #[test]
    fn decodes_padded_and_unpadded_groups() {
        assert_eq!(decoded("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(decoded("aGk").unwrap(), b"hi");
        assert_eq!(decoded("AAAA/+8=").unwrap(), [0, 0, 0, 0xff, 0xef]);
        assert_eq!(decoded("").unwrap(), b"");
        assert!(decoded("a").is_err());
        assert!(decoded("a*==").is_err());
    }
}
