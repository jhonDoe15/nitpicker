//! Problems with a config that leave the project readable. Options of older compilers are unknown to TypeScript 7, and
//! TypeScript 6 takes them without doing anything about them. Content mappers are programs of the project that make code
//! of other files, such as `.astro`. The engine never runs them, and the compiler then reads the project as if the
//! config had none.
const REFUSED_MAPPERS: i64 = 18068;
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

/// Whether the problem `code` with a config, told as `text`, is one of these. `written` is what the config has at that
/// place.
pub fn is_harmless(code: i64, text: &str, written: &str) -> bool {
    let written = written.trim_matches(['"', '\'']);
    match code {
        REFUSED_MAPPERS => true,
        UNKNOWN_OPTION => OPTIONS.contains(&written),
        UNKNOWN_VALUE => VALUES
            .iter()
            .any(|(option, value)| text.contains(option) && written.eq_ignore_ascii_case(value)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::is_harmless;

    #[test]
    fn takes_only_what_leaves_the_project_readable() {
        let module = "Argument for '--module' option must be: 'commonjs'.";
        let target = "Argument for '--target' option must be: 'es6'.";
        let found = [
            is_harmless(5023, "Unknown compiler option 'charset'.", "\"charset\""),
            is_harmless(5023, "Unknown compiler option 'charsets'.", "\"charsets\""),
            is_harmless(6046, module, "\"None\""),
            is_harmless(6046, module, "\"es3\""),
            is_harmless(6046, target, "'es3'"),
            is_harmless(1005, "'}' expected.", "\"charset\""),
            is_harmless(18068, "Content mappers require a flag.", "\"contentMappers\""),
        ];
        assert_eq!(found, [true, false, true, false, true, false, true]);
    }
}
