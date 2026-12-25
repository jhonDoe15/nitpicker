use memchr::{memchr, memchr3, memmem};
use std::cell::OnceCell;

#[cfg(test)]
thread_local! {
    /// How many texts this thread went through.
    static SCANS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Which bytes of a text are code, worked out when first asked.
pub(super) struct Code<'t> {
    text: &'t str,
    found: OnceCell<Vec<bool>>,
}

impl<'t> Code<'t> {
    pub(super) fn of(text: &'t str) -> Code<'t> {
        Code {
            text,
            found: OnceCell::new(),
        }
    }

    pub(super) fn bytes(&self) -> &[bool] {
        self.found.get_or_init(|| code_bytes(self.text))
    }
}

/// For each byte, whether it is code: not inside a comment, a string, a text block or a character literal.
fn code_bytes(text: &str) -> Vec<bool> {
    #[cfg(test)]
    SCANS.set(SCANS.get() + 1);
    let bytes = text.as_bytes();
    let mut code = vec![true; bytes.len()];
    let mut at = 0;
    while let Some(found) = memchr3(b'/', b'"', b'\'', &bytes[at..]) {
        at += found;
        let rest = &bytes[at..];
        let skipped = match rest {
            [b'/', b'/', ..] => memchr(b'\n', rest).unwrap_or(rest.len()),
            [b'/', b'*', ..] => memmem::find(&rest[2..], b"*/").map_or(rest.len(), |close| close + 4),
            [b'/', ..] => {
                at += 1;
                continue;
            }
            [b'"', b'"', b'"', ..] => closing(rest, 3, b"\"\"\""),
            _ => closing(rest, 1, &rest[..1]),
        };
        code[at..at + skipped].fill(false);
        at += skipped;
    }
    code
}

/// The length of a literal that opens with `quote` and ends at the next `quote` not escaped by a backslash.
fn closing(rest: &[u8], open: usize, quote: &[u8]) -> usize {
    let mut at = open;
    while at < rest.len() {
        if rest[at] == b'\\' {
            at += 2;
            continue;
        }
        if rest[at..].starts_with(quote) {
            return at + quote.len();
        }
        if quote.len() == 1 && rest[at] == b'\n' {
            return at;
        }
        at += 1;
    }
    rest.len()
}

#[cfg(test)]
mod tests {
    use super::{SCANS, code_bytes};

    /// The text with every byte that is no code as a `-`.
    fn shown(text: &str) -> String {
        text.bytes()
            .zip(code_bytes(text))
            .map(|(byte, code)| if code { char::from(byte) } else { '-' })
            .collect()
    }

    #[test]
    fn comments_and_literals_are_no_code() {
        for (text, wanted) in [
            ("a / b // c\nd", "a / b ----\nd"),
            ("a /* b \n */ c /**/ d", "a --------- c ---- d"),
            ("a /* b", "a ----"),
            ("a /*/ b", "a -----"),
            ("a // b", "a ----"),
            ("a /", "a /"),
            ("a \"b\\\"c\" d", "a ------ d"),
            ("a \"b\nc", "a --\nc"),
            ("a \"", "a -"),
            ("a '\"' b '\\'' c", "a --- b ---- c"),
            ("a \"\"\"\n b \" \\\"\"\" c \"\"\" d", "a ------------------- d"),
            ("a \"\\", "a --"),
        ] {
            assert_eq!(shown(text), wanted, "{text:?}");
        }
    }

    #[test]
    fn a_text_is_gone_through_once_for_all_scans() {
        let text = "class A { void m(Object o) { try { (x) = 0_1; } catch (E | @N F e) { \
            if (o instanceof p.B(var when)) { y = 01d; } } } }";
        SCANS.set(0);
        assert!(super::super::masked(text).is_some());
        assert_eq!(SCANS.get(), 1);
    }
}
