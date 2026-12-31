//! `settled-files` on small scripts, JSON and YAML files: only what Prettier would keep is settled.
use std::path::PathBuf;
use std::process::Command;

const OPTIONS: &str = r#"{"arrowParens":"always","bracketSameLine":false,"bracketSpacing":true,
"embeddedLanguageFormatting":"auto","endOfLine":"lf","jsxSingleQuote":false,"objectWrap":"preserve","printWidth":100,
"quoteProps":"as-needed","semi":true,"singleAttributePerLine":false,"singleQuote":true,"tabWidth":2,
"trailingComma":"all","useTabs":false}"#;

/// The names of the settled files among `files`.
fn settled(name: &str, files: &[(&str, &str)], options: &str) -> Vec<String> {
    let root: PathBuf = std::env::temp_dir().join(format!("nitpicker-settled-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("folder");
    let listed = files.iter().map(|(file, text)| {
        std::fs::write(root.join(file), text).expect("file");
        format!("{}\t{file}", root.join(file).display())
    });
    let listed: Vec<String> = listed.collect();
    let list = root.join("files.tsv");
    std::fs::write(&list, listed.join("\n")).expect("list");
    let run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["settled-files", "--options", options, "--files"])
        .arg(&list)
        .output()
        .expect("engine");
    std::fs::remove_dir_all(&root).expect("clean folder");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let text = String::from_utf8(run.stdout).expect("text");
    text.lines().filter(|line| !line.is_empty()).map(String::from).collect()
}

#[test]
fn a_formatted_script_is_settled() {
    let files = [
        ("plain.ts", "const a = { b: 'c' };\n"),
        ("markup.tsx", "export const A = () => <p id=\"x\">{a}</p>;\n"),
        ("template.ts", "const a = `b ${c}`;\nconst d = String.raw`e`;\n"),
        ("empty.ts", ""),
        ("spaced.ts", "const a  = 1;\n"),
        ("broken.ts", "const = ;\n"),
        ("windows.ts", "const a = 1;\r\n"),
    ];
    assert_eq!(
        settled("plain", &files, OPTIONS),
        ["plain.ts", "markup.tsx", "template.ts", "empty.ts"]
    );
}

#[test]
fn a_script_with_a_form_that_prettier_prints_apart_is_not_settled() {
    let files = [
        ("directive.ts", "// oxfmt-ignore\nconst a   =   1;\n"),
        ("union.ts", "type A =\n  | 'a'\n  | 'b';\n"),
        ("infer.ts", "type A<T> = T extends [string & (infer U)] ? U : never;\n"),
        ("field.tsx", "class K {\n  x = <p id=\"x\" />;\n}\n"),
        (
            "cast.tsx",
            "export const Card = () => <span>{/** @type {x} */ (1)}</span>;\n",
        ),
    ];
    assert!(settled("apart", &files, OPTIONS).is_empty());
}

#[test]
fn a_script_with_a_template_in_another_language_is_not_settled() {
    let files = [
        ("css.ts", "const a = css`\n  color:red;\n`;\n"),
        ("global.ts", "const a = css.global`\n  color:red;\n`;\n"),
        (
            "styled.ts",
            "const a = styled(Button).attrs({ b })`\n  color:red;\n`;\n",
        ),
        ("extend.ts", "const a = Button.extend`\n  color:red;\n`;\n"),
        ("typed.ts", "const a = styled.div<Props>`\n  color:red;\n`;\n"),
        ("gql.ts", "const a = gql`\n  {a}\n`;\n"),
        ("call.ts", "const a = graphql(schema, `\n  {a}\n`);\n"),
        ("html.ts", "const a = html`<div   class=\"x\"></div>`;\n"),
        ("marked.ts", "const a = /* HTML */ `<div   class=\"x\"></div>`;\n"),
        ("markdown.ts", "const a = md`\n  *  a\n`;\n"),
        ("prop.tsx", "const a = <p css={`color:red;`} />;\n"),
        ("style.tsx", "const a = <style jsx>{`\n  a{color:red}\n`}</style>;\n"),
        ("angular.ts", "@Component({ template: `<a   b></a>` })\nclass A {}\n"),
    ];
    assert!(settled("embedded", &files, OPTIONS).is_empty());
}

#[test]
fn no_script_is_settled_with_options_the_formatter_does_not_have() {
    let files = [("plain.ts", "const a = 1;\n")];
    let auto = OPTIONS.replace("\"lf\"", "\"auto\"");
    let unknown = OPTIONS.replace("\"semi\":", "\"plugins\":[],\"semi\":");
    assert_eq!(settled("options", &files, OPTIONS), ["plain.ts"]);
    assert!(settled("auto", &files, &auto).is_empty());
    assert!(settled("unknown", &files, &unknown).is_empty());
}

#[test]
fn json_is_settled_as_prettier_prints_it() {
    let files = [
        ("plain.json", "{ \"a\": 1 }\n"),
        ("spaced.json", "{\"a\":1}\n"),
        ("package.json", "{\n  \"a\": 1\n}\n"),
    ];
    assert_eq!(settled("json", &files, OPTIONS), ["plain.json", "package.json"]);
}

#[test]
fn block_style_yaml_is_settled() {
    let files = [("plain.yaml", "a:\n  - b\n"), ("flow.yml", "a: {b: 1}\n")];
    assert_eq!(settled("yaml", &files, OPTIONS), ["plain.yaml"]);
}

#[test]
fn a_script_that_prettier_may_refuse_or_print_apart_is_not_settled() {
    let refused = [
        "break;\n",
        "continue;\n",
        "x: break y;\n",
        "label: label: x();\n",
        "class A {\n  constructor() {}\n  constructor() {}\n}\n",
        "class A {\n  #a;\n  #a;\n}\n",
        "class A {\n  constructor() {\n    super();\n  }\n}\n",
        "class A {\n  a = arguments;\n}\n",
        "({ __proto__: 1, __proto__: 2 });\n",
        "let let = 1;\n",
        "function f(a = 1) {\n  'use strict';\n}\n",
        "async function f(a = await 1) {}\n",
        "<!-- a\n",
    ];
    let names: Vec<String> = (0..refused.len()).map(|index| format!("{index}.js")).collect();
    let files: Vec<(&str, &str)> = names.iter().map(String::as_str).zip(refused).collect();
    assert_eq!(settled("refused", &files, OPTIONS), Vec::<String>::new());
    let typed = [
        ("octal.ts", "const x = 010;\n"),
        ("decimal.ts", "x = 08.1;\n"),
        ("escape.ts", "const a = '\\01';\n"),
    ];
    assert_eq!(settled("typed", &typed, OPTIONS), Vec::<String>::new());
    let mapped = [("mapped.ts", "type A = {\n  [K in T]: V;\n};\n")];
    let collapse = OPTIONS.replace("\"preserve\",", "\"collapse\",");
    assert!(settled("collapse", &mapped, &collapse).is_empty());
    let no_tabs = OPTIONS.replace("\"tabWidth\":2", "\"tabWidth\":0");
    assert!(settled("tabless", &[("a.ts", "const a = 1;\n")], &no_tabs).is_empty());
}
