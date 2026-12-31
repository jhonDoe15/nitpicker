use super::extension;
use crate::engine::source::read_source;
use crate::engine::{Language, runner};
use crate::java::Java;
use std::path::{Path, PathBuf};

pub(super) fn declares_nothing(source: &Path) -> bool {
    match extension(source) {
        "java" => java_declares_nothing(&source.to_path_buf()),
        language => {
            let nests = language != "groovy";
            let code = read_source(source, None).filter(|(text, _)| nests || !text.contains("\\u"));
            code.and_then(|(text, _)| uncommented(&text, nests))
                .is_some_and(|code| only_header(&code))
        }
    }
}

fn java_declares_nothing(source: &PathBuf) -> bool {
    let Some(file) = runner::parse(source, &Java) else {
        return false;
    };
    let header = |kind: &str| {
        matches!(
            kind,
            "package_declaration"
                | "import_declaration"
                | "module_import_declaration"
                | "line_comment"
                | "block_comment"
                | ";"
        )
    };
    let root = file.tree.root_node();
    !Java.broken(&file) && root.children(&mut root.walk()).all(|part| header(part.kind()))
}

fn uncommented(text: &str, nests: bool) -> Option<String> {
    let (mut code, mut rest, mut depth) = (String::new(), text, 0usize);
    while let Some(letter) = rest.chars().next() {
        let taken = if rest.starts_with("/*") && (nests || depth == 0) {
            depth += 1;
            2
        } else if depth > 0 && rest.starts_with("*/") {
            depth -= 1;
            code.push(' ');
            2
        } else if depth == 0 && rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else {
            if depth == 0 {
                code.push(letter);
            }
            letter.len_utf8()
        };
        rest = &rest[taken..];
    }
    (depth == 0).then_some(code)
}

fn only_header(code: &str) -> bool {
    code.split(['\n', ';']).all(|line| {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words[..] {
            [] => true,
            ["package" | "import", name] | ["import", "static", name] | ["import", name, "as", _] => dotted(name),
            _ => false,
        }
    })
}

fn dotted(name: &str) -> bool {
    name.chars()
        .all(|letter| letter.is_alphanumeric() || "_$.*`".contains(letter))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nothing_in(name: &str, text: &str) -> bool {
        let file = std::env::temp_dir().join(format!("nitpicker-codeless-{}-{name}", std::process::id()));
        std::fs::write(&file, text).expect("source");
        let nothing = declares_nothing(&file);
        std::fs::remove_file(file).expect("cleanup");
        nothing
    }

    #[test]
    fn a_java_source_without_code_declares_nothing() {
        for text in [
            "",
            "\n \n",
            "// class A {}\r\n",
            "/* class A {} */",
            "package p;;\nimport java.util.*;\n// class A {}\n",
        ] {
            assert!(nothing_in("Empty.java", text), "{text:?}");
        }
        let declaring = [
            "class A {}",
            "/* a */ enum B { C }",
            "@interface D {}",
            "record E() {}",
            "interface F {}",
            "void main() {}",
        ];
        let unreadable = ["/* class A {}", "// a \\u000a class A {}", "class", "{"];
        for text in declaring.iter().chain(&unreadable) {
            assert!(!nothing_in("Code.java", text), "{text:?}");
        }
        assert!(!declares_nothing(Path::new("/no/such/Source.java")));
    }

    #[test]
    fn a_kotlin_groovy_or_scala_source_without_code_declares_nothing() {
        for text in [
            "",
            "/* a /* nested */ class A */",
            "package p.q\nimport a.b.C as D\nimport static a.B.*\n// class A\n",
        ] {
            assert!(
                nothing_in("Empty.kt", text) && nothing_in("Empty.scala", text),
                "{text:?}"
            );
        }
        for text in [
            "class A",
            "/* a",
            "package p { class A }",
            "package object p",
            "fun a() = 1",
            "import a.b; class C",
            "/* a */ */",
        ] {
            assert!(
                !nothing_in("Code.kt", text) && !nothing_in("Code.groovy", text),
                "{text:?}"
            );
        }
        assert!(nothing_in("Empty.groovy", "package p\n/* src/* only */\n// class A\n"));
        for text in [
            "/* src/* only */\nclass A {}\n/* **/*.txt */",
            "// a \\u000a class A {}",
        ] {
            assert!(!nothing_in("Code.groovy", text), "{text:?}");
        }
    }
}
