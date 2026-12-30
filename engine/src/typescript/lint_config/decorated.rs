//! Whether a file has a decorator.
use crate::engine::encoding::typescript_lossy;
use crate::typescript::with_parsed;
use oxc_ast::ast::Decorator;
use oxc_ast_visit::Visit;
use std::path::Path;

#[derive(Default)]
struct Search {
    has_decorator: bool,
}

impl<'a> Visit<'a> for Search {
    fn visit_decorator(&mut self, _: &Decorator<'a>) {
        self.has_decorator = true;
    }
}

fn may_have_decorator(text: &str) -> bool {
    let is_name_start = |c: &u8| c.is_ascii_alphabetic() || matches!(c, b'_' | b'$');
    text.as_bytes()
        .windows(2)
        .any(|pair| pair[0] == b'@' && is_name_start(&pair[1]))
}

/// A file that does not parse counts as one that has a decorator.
pub fn is_decorated(root: &Path, file: &str) -> Result<bool, String> {
    let bytes = std::fs::read(root.join(file)).map_err(|problem| format!("cannot read {file}: {problem}"))?;
    let text = typescript_lossy(&bytes);
    if !may_have_decorator(&text) {
        return Ok(false);
    }
    Ok(with_parsed(file, &text, |parsed| {
        let mut search = Search::default();
        search.visit_program(parsed.program);
        parsed.panicked || !parsed.errors.is_empty() || search.has_decorator
    }))
}

#[cfg(test)]
mod tests {
    use super::is_decorated;

    #[test]
    fn finds_decorators_but_not_what_looks_like_one() {
        let root = std::env::temp_dir().join(format!("nitpicker-decorated-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("folder");
        let utf16: Vec<u8> = "\u{feff}@Injectable()\nexport class A {}\n"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        let files: [(&str, &[u8], bool); 5] = [
            ("wide.ts", &utf16, true),
            ("plain.ts", b"export const b = 1;\n", false),
            (
                "comment.ts",
                b"/**\n * @param value\n */\nexport const h = (value: string) => value;\n",
                false,
            ),
            ("member.ts", b"class C { @Input() name = ''; }\n", true),
            ("broken.ts", b"@Broken(\nexport class I {}\n", true),
        ];
        for (file, text, _) in files {
            std::fs::write(root.join(file), text).expect("file");
        }
        let found = files.map(|(file, ..)| is_decorated(&root, file));
        std::fs::remove_dir_all(&root).expect("cleanup");
        assert_eq!(found, files.map(|(.., expected)| Ok(expected)));
    }
}
