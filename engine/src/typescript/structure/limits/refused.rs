//! What TypeScript says about a file that has no usable tree. Its words are part of the report, and the parser that
//! reads all other files says the same in other ones.
use tsrs_ast::SourceFileParseOptions;
use tsrs_core::ensure_script_kind_from_file_name;
use tsrs_parser::parse_source_file;

/// Problems of strict mode only, which a script may have.
const SLOPPY_MODE: [i32; 4] = [1121, 1487, 1488, 1489];
const SCRIPTS: [&str; 3] = [".js", ".cjs", ".jsx"];

/// TypeScript's reasons not to take the text, or `None` when it takes it. Its parser stops the run on a path that is
/// not absolute with `/` only, and reads no more of it than the ending, so it gets the name in the root folder.
pub fn reason(path: &str, text: &str) -> Option<String> {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let options = SourceFileParseOptions {
        file_name: format!("/{name}"),
        ..SourceFileParseOptions::default()
    };
    let is_script = SCRIPTS.iter().any(|ending| path.to_lowercase().ends_with(ending));
    let parsed = parse_source_file(options, text, ensure_script_kind_from_file_name(path));
    let problems = parsed.diagnostics().iter();
    let blocking = problems.filter(|problem| !(is_script && SLOPPY_MODE.contains(&problem.code())));
    let said: Vec<String> = blocking.map(|problem| problem.localize()).collect();
    (!said.is_empty()).then(|| said.join("; "))
}

#[cfg(test)]
mod tests {
    use super::reason;

    /// The texts are what `ts.createSourceFile` of TypeScript 6 reports.
    #[test]
    fn says_what_typescript_says() {
        let cases = [
            ("src/broken.ts", "export function open( {\n", Some("'}' expected.")),
            ("a.ts", "const = ;", Some("Variable declaration expected.")),
            (
                "b.tsx",
                "const a = <div>;",
                Some("JSX element 'div' has no corresponding closing tag.; '</' expected."),
            ),
            (
                "c.js",
                "var a = 010; const = 1",
                Some("Variable declaration expected.; Variable declaration expected."),
            ),
            (
                "d.ts",
                "type A = { a.b };\nfunction f<T x>() {}",
                Some("Property or signature expected.; Declaration or statement expected.; ',' expected."),
            ),
            ("e.js", "const x: number = 1; let = = 3", Some("Expression expected.")),
            ("f.js", "var a = 010;", None),
            ("C:\\work\\g.ts", "const = ;", Some("Variable declaration expected.")),
        ];
        for (file, text, said) in cases {
            assert_eq!(reason(file, text).as_deref(), said, "{file}");
        }
    }
}
