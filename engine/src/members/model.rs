//! The closed sets of a project, the switches over them, and what is declared about the values they switch over.
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

/// An enum or a union of literals, with everything it can hold.
#[derive(Clone, Debug)]
pub struct ClosedSet {
    /// `Outer.Status` for a nested Java enum.
    pub name: String,
    pub members: Vec<String>,
    pub file: String,
    /// The members are written with the name of the set: `Status.Open`.
    pub qualified: bool,
    /// The property that tells the objects of a union apart.
    pub tag: Option<String>,
}

/// What a value is declared as.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Over {
    /// The type as written: `Status`, `types.Status`.
    Type(String),
    /// A property or a getter of a value, whose own type is written too when it is known.
    Member { owner: Option<String>, name: String },
    /// Declared as something that is no name, such as `string`.
    Other,
    #[default]
    Unknown,
}

impl Over {
    /// The property `name` of a value that is declared like this.
    pub fn member(self, name: &str) -> Over {
        let owner = match self {
            Over::Type(owner) => Some(owner),
            Over::Other => return Over::Other,
            _ => None,
        };
        Over::Member {
            owner,
            name: name.to_string(),
        }
    }
}

/// Where an unnamed member goes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Form {
    #[default]
    Default,
    LastBranch,
    NoBranch,
}

/// A `switch`, a chain of `if`s or a nested conditional.
#[derive(Clone, Debug, Default)]
pub struct Switch {
    pub form: Form,
    pub file: String,
    /// The line of the default arm.
    pub line: usize,
    pub column: usize,
    pub over: Over,
    /// The switched value as written.
    pub value: String,
    pub named: Vec<String>,
    /// What stands before the names, when all have the same: `Status` in `case Status.Open`.
    pub owner: Option<String>,
    pub fallback: String,
    /// The default shares its arm with a named member.
    pub is_shared: bool,
    /// The function around the switch.
    pub around: String,
    /// The statement after the switch.
    pub after: String,
}

/// A property, field or method without parameters, and its type.
pub struct Field {
    pub owner: String,
    pub name: String,
    pub over: Over,
    pub file: String,
}

/// An imported name: where from, and its name there (`*` for the whole module).
pub struct Import {
    pub source: String,
    pub name: String,
}

/// What a file names.
#[derive(Default)]
pub struct Names {
    /// The Java package.
    pub package: String,
    pub imports: HashMap<String, Import>,
    /// The packages, modules or classes whose names the file all takes in or passes on.
    pub wildcards: Vec<String>,
    /// What it passes on by name: `export { Status } from './status'`.
    pub passed_on: HashMap<String, Import>,
    pub types: HashSet<String>,
}

#[derive(Default)]
pub struct Read {
    pub sets: Vec<ClosedSet>,
    pub switches: Vec<Switch>,
    pub fields: Vec<Field>,
    pub names: HashMap<String, Names>,
}

/// Code that rejects or records what it got.
static LOUD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?xi)
            \bthrow\b|\bnever\b|\bnew\s+\w*(?:Error|Exception)\b|\b(?:console|log|logger)\w*\s*(?:\(\s*\))?\s*\.
            |(?:assert|never|exhaust|unreachable|absurd|invariant|unexpected|unknown|unsupported|unhandled|invalid
            |illegal|fail|panic|error|warn|bug|not_?(?:supported|implemented))\w*\s*\(",
    )
    .expect("pattern")
});
static TEXT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?s)"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|`(?:\\.|[^`\\])*`"#).expect("pattern"));
/// A sentence that says that it does not know the value.
static SAID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?xi)
            unexpected|unknown|unsupported|unhandled|unrecogni[sz]ed|invalid|illegal
            |not\ (?:supported|implemented|handled|found)|\bno\ [\w\ ]*\bfound",
    )
    .expect("pattern")
});

static SLOT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\$\{([^}]*)\}").expect("pattern"));

/// The code without its texts, keeping what a template puts into one.
fn code(written: &str) -> String {
    let kept = |text: &regex::Captures| {
        if text[0].starts_with('`') {
            SLOT.captures_iter(&text[0])
                .map(|slot| format!(" {} ", &slot[1]))
                .collect()
        } else {
            "''".to_string()
        }
    };
    TEXT.replace_all(written, kept).into_owned()
}

fn is_loud(code: &str) -> bool {
    let says = |text: regex::Match| text.as_str().split_whitespace().count() > 2 && SAID.is_match(text.as_str());
    TEXT.find_iter(code).any(says) || LOUD.is_match(&TEXT.replace_all(code, "''"))
}

pub fn mentions(text: &str, name: &str) -> bool {
    let is_word = |found: char| found.is_alphanumeric() || found == '_' || found == '$';
    !name.is_empty()
        && text
            .match_indices(name)
            .any(|(at, _)| !text[..at].ends_with(is_word) && !text[at + name.len()..].starts_with(is_word))
}

impl Switch {
    pub fn is_loud(&self) -> bool {
        is_loud(&self.fallback) || is_loud(&self.after)
    }

    /// The fallback works with the value itself, as in `default: return titleCase(status)`; a text that only spells
    /// its name is no use of it.
    pub fn passes_on(&self) -> bool {
        mentions(&code(&self.fallback), &self.value) || self.used_after(&self.value)
    }

    /// Without a last branch, a member nothing matches goes on to the next statement.
    fn used_after(&self, name: &str) -> bool {
        self.form == Form::NoBranch && mentions(&code(&self.after), name)
    }

    /// The fallback works with the object that holds the value.
    pub fn passes_on_holder(&self) -> bool {
        self.value
            .rsplit_once('.')
            .is_some_and(|(holder, _)| mentions(&code(&self.fallback), holder) || self.used_after(holder))
    }

    pub fn names_all(&self, members: &[String]) -> bool {
        members.iter().all(|member| self.named.contains(member))
    }
}

pub fn is_java(file: &str) -> bool {
    file.ends_with(".java")
}

pub fn last(written: &str) -> &str {
    written.rsplit('.').next().unwrap_or(written)
}
