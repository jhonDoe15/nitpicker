//! What is read from text: the files that attributes name, and the declarations inside macros.
use regex::Regex;
use std::sync::LazyLock;

/// Whether the text can declare a module or include a file: by `mod`, `include!`, or a macro at the start of a line.
pub fn declares(text: &str) -> bool {
    static CALLED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^(?:\w+::)*\w+!").expect("regex"));
    text.contains("mod") || text.contains("include") || CALLED.is_match(text)
}

/// The files that `#[path = ".."]` and `#[cfg_attr(.., path = "..")]` name, and whether the module is also looked
/// for by its name. A path that only a test build uses is left out.
pub fn paths(attributes: &[&str]) -> (Vec<String>, bool) {
    static PATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r##"\bpath\s*=\s*(r?#*"[^"]*"#*)"##).expect("regex"));
    let (mut found, mut by_name) = (Vec::new(), true);
    for attribute in attributes {
        let inner = attribute
            .trim_start_matches('#')
            .trim_start()
            .trim_start_matches('[')
            .trim_start();
        let conditional = inner.starts_with("cfg_attr");
        if conditional && for_tests(inner) || !conditional && !inner.starts_with("path") {
            continue;
        }
        let named: Vec<String> = PATH.captures_iter(inner).filter_map(|path| string(&path[1])).collect();
        by_name &= conditional || named.is_empty();
        found.extend(named);
    }
    (found, by_name)
}

fn for_tests(attribute: &str) -> bool {
    let Some((_, inside)) = attribute.split_once('(') else {
        return false;
    };
    crate::rust::parts(inside)
        .first()
        .is_some_and(|condition| crate::rust::is_test(&[&format!("#[cfg({condition})]")]))
}

/// The text of a string literal, plain or raw.
pub fn string(literal: &str) -> Option<String> {
    let inner = literal.trim_start_matches('r').trim_matches('#');
    Some(inner.strip_prefix('"')?.strip_suffix('"')?.to_string())
}

pub struct Declaration<'t> {
    pub attributes: Vec<&'t str>,
    pub name: &'t str,
}

impl Declaration<'_> {
    /// Whether the call of the macro says which module this is, by its name or its path.
    pub fn is_handed_over(&self) -> bool {
        self.name.starts_with('$')
            || self
                .attributes
                .iter()
                .any(|attribute| attribute.contains("path") && attribute.contains('$'))
    }
}

/// The modules without a body that the text of a macro declares; the name is `$name` when the macro is handed it.
pub fn declarations(text: &str) -> Vec<Declaration<'_>> {
    static DECLARED: LazyLock<Regex> = LazyLock::new(|| {
        let before = r"((?:(?:#\[(?:[^\[\]]|\[[^\[\]]*\])*\]|//[^\n]*)\s*)*)";
        Regex::new(&format!(
            r"{before}(?:pub(?:\s*\([^)]*\))?\s+|\$\w+\s+)?\bmod\s+(?:r#)?(\$?\w+)\s*;"
        ))
        .expect("regex")
    });
    static ATTRIBUTE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?m)#\[(?:[^\[\]]|\[[^\[\]]*\])*\]|//[^\n]*").expect("regex"));
    let read = |found: regex::Captures<'_>| {
        let (before, name) = (
            found.get(1).expect("group").range(),
            found.get(2).expect("group").range(),
        );
        let attributes = ATTRIBUTE.find_iter(&text[before]).map(|found| found.as_str());
        Declaration {
            attributes: attributes.filter(|found| found.starts_with('#')).collect(),
            name: &text[name],
        }
    };
    DECLARED.captures_iter(text).map(read).collect()
}
