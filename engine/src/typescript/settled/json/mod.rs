//! Whether Prettier surely keeps a JSON file as it is; no also stands for "only Prettier can tell". `package.json`,
//! `package-lock.json` and `composer.json` are printed as `JSON.stringify` does, other files as Prettier's `json`
//! printer does: an object breaks when a line break follows its `{` or an entry has a blank line after it, an array
//! when it has two or more entries that are all objects or all arrays of two or more, both when an entry breaks or the
//! line is too long, and an array of numbers fills its lines. Prettier refuses some files that repeat a `__proto__`
//! key, so a file that names it is its own to judge.
mod print;
mod read;

use super::options::DataLayout;

const PRINTED_LIKE_STRINGIFY: [&str; 3] = ["package.json", "package-lock.json", "composer.json"];

pub fn is_settled(file: &str, text: &str, layout: &DataLayout) -> bool {
    let is_stringified = std::path::Path::new(file).file_name().is_some_and(|name| {
        PRINTED_LIKE_STRINGIFY
            .iter()
            .any(|known| name.eq_ignore_ascii_case(known))
    });
    let printed = read::value(text).and_then(|value| {
        if is_stringified {
            print::stringified(&value)
        } else {
            print::prettier(&value, layout.width)
        }
    });
    layout.is_plain
        && !text.contains("__proto__")
        && printed.is_some_and(|printed| text.strip_suffix('\n') == Some(printed.as_str()))
}

#[cfg(test)]
mod tests {
    use super::{DataLayout, is_settled};

    fn kept(file: &str, text: &str) -> bool {
        is_settled(
            file,
            text,
            &DataLayout {
                width: 30,
                single_quote: false,
                is_plain: true,
            },
        )
    }

    #[test]
    fn json_is_kept_only_as_it_is_printed() {
        assert!(kept("a.json", "{ \"a\": 1, \"b\": [true, null] }\n"));
        assert!(kept("a.json", "{\n  \"a\": { \"b\": 1 }\n}\n"));
        assert!(kept(
            "a.json",
            "[\n  { \"a\": 1, \"b\": 2 },\n  { \"a\": 1, \"b\": 2 }\n]\n"
        ));
        assert!(!kept("a.json", "{\"a\":1}\n"));
        assert!(!kept("a.json", "{ \"a\": 1 }\r\n"));
        assert!(!kept("a.json", "// c\n{ \"a\": 1 }\n"));
        assert!(!kept("a.json", "[1.0]\n"));
        assert!(!kept("a.json", ""));
        assert!(!kept("a.json", "{ \"__proto__\": 1 }\n"));
        assert!(!kept("Package.json", "{ \"a\": 1 }\n"));
    }

    #[test]
    fn a_package_file_is_kept_only_as_json_stringify_prints_it() {
        assert!(kept("b/package.json", "{\n  \"a\": [\n    1\n  ],\n  \"b\": {}\n}\n"));
        assert!(!kept("b/package.json", "{ \"a\": 1 }\n"));
        assert!(!kept("b/package.json", "{\n  \"a\": 1,\n\n  \"b\": 2\n}\n"));
        assert!(!kept("b/package.json", "{\n  \"a\": 1,\n  \"a\": 2\n}\n"));
        assert!(!kept("b/package.json", "{\n  \"a\": \"\\u0041\"\n}\n"));
        assert!(!kept("b/package.json", "{\n  \"2\": 1,\n  \"1\": 2\n}\n"));
    }

    #[test]
    fn deep_nesting_is_left_to_prettier() {
        let deep = format!("{}{}\n", "[".repeat(100_000), "]".repeat(100_000));
        assert!(!kept("a.json", &deep));
    }
}
