use std::fmt::Write;

pub fn parse(text: &str) -> u8 {
    let value = text.trim().parse::<u8>().unwrap();
    let mut out = String::new();
    out.push_str(&format!("{value}"));
    let _ = write!(out, "{}", value);
    value
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses() {
        assert_eq!(super::parse("1"), "1".parse::<u8>().unwrap());
    }
}
