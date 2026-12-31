/// A message of Checkstyle: the key a project may replace it by, and its `java.text.MessageFormat` text.
#[derive(Clone, Copy)]
pub struct Message {
    pub key: &'static str,
    pub text: &'static str,
}

impl Message {
    pub const fn new(key: &'static str, text: &'static str) -> Message {
        Message { key, text }
    }
}

/// `MessageFormat.format` for plain `{0}` places: `''` is a quote, and text between single quotes stands as written.
pub fn formatted(text: &str, arguments: &[&str]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut is_quoted = false;
    let mut rest = text.chars();
    while let Some(next) = rest.next() {
        match next {
            '\'' if rest.as_str().starts_with('\'') => {
                rest.next();
                out.push('\'');
            }
            '\'' => is_quoted = !is_quoted,
            '{' if !is_quoted => {
                let (place, after) = rest.as_str().split_once('}').unwrap_or((rest.as_str(), ""));
                match place.parse::<usize>().ok().and_then(|at| arguments.get(at)) {
                    Some(argument) => out.push_str(argument),
                    None => out.push_str(&format!("{{{place}}}")),
                }
                rest = after.chars();
            }
            plain => out.push(plain),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::formatted;

    #[test]
    fn places_and_quotes_read_as_java_does() {
        let cases = [
            ("No ''{0}'' it's {0} here", "No 'a' its {0} here"),
            ("No '{0}' x", "No {0} x"),
            ("{1}={0}", "b=a"),
            ("{2}", "{2}"),
            ("plain", "plain"),
        ];
        for (written, wanted) in cases {
            assert_eq!(formatted(written, &["a", "b"]), wanted, "{written}");
        }
    }
}
