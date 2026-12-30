//! Options of older compilers that TypeScript 7 does not know. TypeScript 6 takes them without doing anything about
//! them, so a config that still has one is as good as without it.
const UNKNOWN_OPTION: i64 = 5023;
const UNKNOWN_VALUE: i64 = 6046;
const OPTIONS: [&str; 9] = [
    "charset",
    "importsNotUsedAsValues",
    "keyofStringsOnly",
    "noImplicitUseStrict",
    "noStrictGenericChecks",
    "out",
    "preserveValueImports",
    "suppressExcessPropertyErrors",
    "suppressImplicitAnyIndexErrors",
];
const VALUES: [(&str, &str); 2] = [("'--module'", "none"), ("'--target'", "es3")];

/// Whether the problem `code` with a config, told as `text`, is about such an option. `written` is what the config has
/// at that place.
pub fn is_forgotten(code: i64, text: &str, written: &str) -> bool {
    let written = written.trim_matches(['"', '\'']);
    match code {
        UNKNOWN_OPTION => OPTIONS.contains(&written),
        UNKNOWN_VALUE => VALUES
            .iter()
            .any(|(option, value)| text.contains(option) && written.eq_ignore_ascii_case(value)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::is_forgotten;

    #[test]
    fn takes_only_what_older_compilers_had() {
        let module = "Argument for '--module' option must be: 'commonjs'.";
        let target = "Argument for '--target' option must be: 'es6'.";
        let found = [
            is_forgotten(5023, "Unknown compiler option 'charset'.", "\"charset\""),
            is_forgotten(5023, "Unknown compiler option 'charsets'.", "\"charsets\""),
            is_forgotten(6046, module, "\"None\""),
            is_forgotten(6046, module, "\"es3\""),
            is_forgotten(6046, target, "'es3'"),
            is_forgotten(1005, "'}' expected.", "\"charset\""),
        ];
        assert_eq!(found, [true, false, true, false, true, false]);
    }
}
