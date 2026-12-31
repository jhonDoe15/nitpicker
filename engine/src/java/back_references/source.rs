use std::path::Path;
use std::sync::LazyLock;

use fancy_regex::Regex as Backtracking;
use rayon::prelude::*;
use regex::Regex;

use super::uses;

macro_rules! pattern {
    ($name:ident, $text:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($text).expect("a valid pattern"));
    };
}

pattern!(
    LITERALS,
    r#""""(?s:.*?)"""|//[^\n]*|/\*(?s:.*?)\*/|"(?:\\[^\n\r\x{2028}\x{2029}]|[^"\\\n])*"|'(?:\\[^\n\r\x{2028}\x{2029}]|[^'\\\n])*'"#
);
pattern!(CLASS, r"(?-u:\b)class\s+([A-Za-z0-9_$]+)");
pattern!(EXTENDS, r"(?-u:\b)extends\s+([A-Za-z0-9_$.]+)");
pattern!(ENTITY, r"@\s*(?:[A-Za-z0-9_.]*\.)?Entity(?-u:\b)");
pattern!(
    PERSISTENT,
    r"@\s*(?:[A-Za-z0-9_.]*\.)?(?:Entity|Embeddable|MappedSuperclass)(?-u:\b)"
);
pattern!(RENAMED, r#"@\s*(?:[A-Za-z0-9_.]*\.)?Entity\s*\(\s*(?:name\s*=\s*)?""#);
pattern!(
    TABLE,
    r#"@\s*(?:[A-Za-z0-9_.]*\.)?Table\s*\([^)]*?(?-u:\b)name\s*=\s*"[\\"`]*([A-Za-z0-9_]+)"#
);
pattern!(MAPPED_BY, r#"(?-u:\b)mappedBy\s*=\s*"([A-Za-z0-9_]+)""#);
pattern!(
    EAGER,
    r"(?-u:\b)FetchType\s*\.\s*EAGER(?-u:\b)|(?-u:\b)fetch\s*=\s*EAGER(?-u:\b)"
);
pattern!(UNFINISHED_ROOT, r#"(?i)(?-u:\b)(?:from|join)\s*"$"#);
pattern!(ELEMENT, r"([A-Za-z0-9_]+)\s*(?:>\s*)*$");

static RELATION: LazyLock<Backtracking> = LazyLock::new(|| {
    let arguments = r"(?:\s*\((?:[^()]|\([^()]*\))*\))?";
    let text = [
        r"@\s*(?:[A-Za-z0-9_.]*\.)?(ManyToOne|OneToOne|OneToMany|ManyToMany)(?![A-Za-z0-9_])",
        &format!("({arguments})"),
        &format!(r"(?:\s*@\s*(?>[A-Za-z0-9_.]+){arguments})*"),
        r"(?:\s*(?<![A-Za-z0-9_])(?:private|protected|public|final|transient)(?![A-Za-z0-9_]))*",
        r"\s*([A-Za-z0-9_.]+(?:\s*<[^;=()]*>)?)\s+([A-Za-z0-9_]+)\s*[;=]",
    ]
    .concat();
    Backtracking::new(&text).expect("a valid pattern")
});

pub struct Declaration {
    pub name: String,
    pub superclass: Option<String>,
    pub persistent: bool,
    pub entity: bool,
    open: usize,
    close: usize,
}

pub struct Relation {
    pub file: String,
    pub owner: String,
    pub annotation: String,
    pub settings: String,
    pub element: String,
    pub field: String,
    pub first: usize,
    pub last: usize,
}

impl Relation {
    pub fn mapped_by(&self) -> Option<&str> {
        MAPPED_BY
            .captures(&self.settings)
            .and_then(|found| found.get(1))
            .map(|name| name.as_str())
    }
}

pub struct Source {
    pub file: String,
    pub text: String,
    pub declarations: Vec<Declaration>,
    /// The text in ASCII lower case, to leave out the files that cannot name an entity.
    pub lower: String,
    /// Whether a string literal ends where a query would name its root.
    pub unfinished_query: bool,
}

pub struct Model {
    pub sources: Vec<Source>,
    pub relations: Vec<Relation>,
}

/// Blanks the matched literals byte for byte, so that offsets agree between the two blanked texts.
fn blanked(text: &str, only_comments: bool) -> String {
    let mut bytes = text.as_bytes().to_vec();
    for found in LITERALS.find_iter(text) {
        if only_comments && !found.as_str().starts_with('/') {
            continue;
        }
        for byte in &mut bytes[found.range()] {
            if *byte != b'\n' {
                *byte = b' ';
            }
        }
    }
    String::from_utf8(bytes).expect("whole characters are blanked")
}

fn depths(text: &str, open: u8, close: u8) -> Vec<i32> {
    let mut depth = 0;
    let steps = text.bytes().map(|byte| {
        depth += i32::from(byte == open) - i32::from(byte == close);
        depth
    });
    std::iter::once(0).chain(steps).collect()
}

fn header_of(text: &str, from: usize) -> (String, Option<usize>) {
    let mut depth = 0;
    let mut header = String::new();
    for (offset, character) in text[from..].char_indices() {
        if depth == 0 && (character == '{' || character == ';') {
            return (header, (character == '{').then_some(from + offset));
        }
        depth += match character {
            '<' => 1,
            '>' => -1,
            _ => 0,
        };
        header.push(if depth == 0 && character != '>' { character } else { ' ' });
    }
    (header, None)
}

fn declarations(raw: &str) -> Vec<Declaration> {
    let text = blanked(raw, false);
    let braces = depths(&text, b'{', b'}');
    let parens = depths(&text, b'(', b')');
    let mut found = Vec::new();
    for matched in CLASS.captures_iter(&text) {
        let (whole, name) = (matched.get(0).expect("a match"), &matched[1]);
        let (header, Some(open)) = header_of(&text, whole.end()) else {
            continue;
        };
        let boundary = (0..whole.start())
            .rev()
            .find(|&index| parens[index] == 0 && matches!(text.as_bytes()[index], b';' | b'{' | b'}'))
            .map_or(0, |index| index + 1);
        let annotations = String::from_utf8_lossy(&raw.as_bytes()[boundary..whole.start()]);
        let close = (open + 1..braces.len()).find(|&index| braces[index] == braces[open]);
        let superclass = EXTENDS
            .captures(&header)
            .map(|parent| parent[1].rsplit('.').next().unwrap_or_default().to_owned());
        found.push(Declaration {
            name: name.to_owned(),
            superclass,
            persistent: PERSISTENT.is_match(&annotations),
            entity: ENTITY.is_match(&text[..open]),
            open,
            close: close.unwrap_or(braces.len()),
        });
    }
    found
}

/// JavaScript counts U+FEFF as white space and U+0085 not, the other way round from the patterns here. Each is
/// replaced by a character of the same length that the patterns class the right way.
fn spaced_as_javascript(text: &str) -> String {
    text.replace('\u{feff}', "\u{3000}").replace('\u{85}', "\u{a4}")
}

pub fn read(path: &Path, file: &str) -> Option<Source> {
    let raw = spaced_as_javascript(&String::from_utf8(std::fs::read(path).ok()?).ok()?);
    let declarations = if file.ends_with(".java") {
        declarations(&raw)
    } else {
        Vec::new()
    };
    let text = blanked(&raw, true);
    let lower = text.to_ascii_lowercase();
    let unfinished_query = uses::literals(&text)
        .iter()
        .any(|literal| UNFINISHED_ROOT.is_match(literal));
    Some(Source {
        file: file.to_owned(),
        text,
        declarations,
        lower,
        unfinished_query,
    })
}

fn line_at(text: &str, index: usize) -> usize {
    text.as_bytes()[..index].iter().filter(|&&byte| byte == b'\n').count() + 1
}

fn relations_in(source: &Source) -> Option<Vec<Relation>> {
    let mut relations = Vec::new();
    if !source.text.contains("ToOne") && !source.text.contains("ToMany") {
        return Some(relations);
    }
    for matched in RELATION.captures_iter(&source.text) {
        let matched = matched.ok()?;
        let group = |index: usize| matched.get(index).map_or("", |found| found.as_str());
        let whole = matched.get(0)?;
        let owner = source
            .declarations
            .iter()
            .rfind(|declared| declared.open < whole.start() && whole.start() < declared.close);
        relations.push(Relation {
            file: source.file.clone(),
            owner: owner.map_or_else(String::new, |declared| declared.name.clone()),
            annotation: group(1).to_owned(),
            settings: group(2).to_owned(),
            element: ELEMENT
                .captures(group(3))
                .map_or_else(String::new, |element| element[1].to_owned()),
            field: group(4).to_owned(),
            first: line_at(&source.text, whole.start()),
            last: line_at(&source.text, whole.end()),
        });
    }
    Some(relations)
}

impl Model {
    pub fn of(sources: Vec<Source>) -> Option<Model> {
        let found: Vec<Vec<Relation>> = sources.par_iter().map(relations_in).collect::<Option<_>>()?;
        Some(Model {
            sources,
            relations: found.into_iter().flatten().collect(),
        })
    }

    pub fn is_only_inverse(&self, relation: &Relation) -> bool {
        let mut inbound = self.relations.iter().filter(|found| found.element == relation.owner);
        let (Some(found), None) = (inbound.next(), inbound.next()) else {
            return false;
        };
        found.owner == relation.element
            && found.annotation == "OneToMany"
            && found.mapped_by() == Some(relation.field.as_str())
            && !EAGER.is_match(&found.settings)
    }

    pub fn is_subclassed_or_inherits(&self, entity: &str) -> bool {
        let all = || self.sources.iter().flat_map(|source| &source.declarations);
        let own: Vec<&Declaration> = all().filter(|declared| declared.name == entity).collect();
        let [only] = own[..] else { return true };
        all().any(|declared| {
            declared.superclass.as_deref() == Some(entity)
                || (declared.persistent && only.superclass.as_ref() == Some(&declared.name) && declared.entity)
        })
    }
}

pub fn is_renamed(text: &str) -> bool {
    RENAMED.is_match(text)
}

pub fn table_name(text: &str) -> Option<String> {
    TABLE.captures(text).map(|found| found[1].to_owned())
}
