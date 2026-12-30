//! The findings on props and options that no caller uses, from the declarations and references the compiler gave.
use super::roles::{File, Role};
use crate::engine::collation::locale_compare;
use crate::project::exceptions::Exceptions;
use crate::project::limits::fill;
use crate::project::rows::ruled::RuleRows;
use crate::project::rows::{Classification, Row};
use regex::Regex;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

/// What React passes itself.
const REACT_PROPS: [&str; 3] = ["children", "key", "ref"];
const CALL: &str = "call";
const ESCAPE: &str = "escape";
static PLATFORM: LazyLock<Regex> = LazyLock::new(|| {
    let names = "ios|android|native|web|windows|macos|desktop|mobile|electron|browser|server|client|node|edge";
    Regex::new(&format!(r"\.(?:{names})$")).expect("a pattern")
});
static EXPORT_LIST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\b)export\s*\{([^}]*)\}").expect("a pattern"));
static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[0-9A-Za-z_$]+").expect("a pattern"));
static TEXTS: LazyLock<Texts> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../../shared/unused-api/unused-api.json")).expect("the texts")
});

#[derive(Deserialize)]
struct Text {
    rule: String,
    found: String,
}

/// Which calls count, for a package only this project uses and for a published one.
#[derive(Deserialize)]
struct Scopes {
    private: String,
    published: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Texts {
    unused_prop: Text,
    unread_prop: Text,
    unused_option: Text,
    scopes: Scopes,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Component,
    Function,
}

#[derive(Deserialize)]
struct Passes {
    all: bool,
    names: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Reference {
    kind: String,
    passes: Option<Passes>,
    role: String,
    package_dir: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Member {
    name: String,
    file_name: String,
    line: usize,
    unread: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Target {
    name: String,
    file_name: String,
    kind: Kind,
    members: Vec<Member>,
    refs: Vec<Reference>,
}

/// The declared props and options with the places that name them.
#[derive(Default, Deserialize)]
pub struct Registry {
    targets: Vec<Target>,
    cloned: Vec<Reference>,
}

/// The modules with a file for each platform. The caller of one may pass what only another reads.
#[derive(Default)]
struct Variants<'f> {
    modules: HashSet<&'f str>,
    exported: HashSet<String>,
}

fn module_name(file: &str) -> &str {
    let name = file.rfind('/').map_or(0, |at| at + 1);
    let stem = match file[name..].rfind('.') {
        Some(dot) if dot > 0 => &file[..name + dot],
        _ => file,
    };
    PLATFORM.find(stem).map_or(stem, |platform| &stem[..platform.start()])
}

impl<'f> Variants<'f> {
    fn of(files: &[File<'f>]) -> Variants<'f> {
        let mut by_module: HashMap<&str, Vec<&str>> = HashMap::new();
        for file in files.iter().filter(|file| file.role == Role::Production) {
            by_module.entry(module_name(file.name)).or_default().push(file.name);
        }
        by_module.retain(|_, files| files.len() > 1);
        let lists = by_module.values().flatten().flat_map(|file| {
            let bytes = std::fs::read(file).unwrap_or_default();
            let text = String::from_utf8_lossy(&bytes);
            let lists = EXPORT_LIST.captures_iter(&text).map(|list| list[1].to_string());
            lists.collect::<Vec<String>>()
        });
        let exported = lists.flat_map(|list| {
            let names = NAME.find_iter(&list).map(|name| name.as_str().to_string());
            names.collect::<Vec<String>>()
        });
        Variants {
            exported: exported.collect(),
            modules: by_module.into_keys().collect(),
        }
    }
}

struct Judge<'j, 'w> {
    files: HashMap<&'j str, &'j File<'w>>,
    variants: Variants<'w>,
    cloned: &'j [Reference],
}

impl Judge<'_, '_> {
    fn is_published(&self, target: &Target) -> bool {
        let owner = self.files.get(target.file_name.as_str()).and_then(|file| file.owner);
        owner.is_some_and(|package| package.published)
    }

    /// Tests count only for a published package, and only its own.
    fn counts(&self, target: &Target, reference: &Reference) -> bool {
        let owner = self.files.get(target.file_name.as_str()).and_then(|file| file.owner);
        let is_own =
            || owner.is_some_and(|package| package.published && reference.package_dir.as_ref() == Some(&package.dir));
        reference.role == "production" || is_own()
    }

    /// The members no caller passes, unless a call may pass any of them.
    fn unpassed<'t>(&self, target: &'t Target, references: &[&Reference]) -> Vec<&'t Member> {
        let is_component = target.kind == Kind::Component;
        let cloned = (self.cloned.iter()).filter(|reference| is_component && self.counts(target, reference));
        let is_judged = references.iter().any(|reference| reference.kind == CALL)
            && references.iter().all(|reference| reference.kind != ESCAPE);
        let passing: Vec<&Passes> = (references.iter().copied().chain(cloned))
            .filter_map(|reference| reference.passes.as_ref())
            .collect();
        if !is_judged || passing.iter().any(|passes| passes.all) {
            return Vec::new();
        }
        let passed: HashSet<&String> = passing.iter().flat_map(|passes| &passes.names).collect();
        (target.members.iter())
            .filter(|member| !passed.contains(&member.name))
            .collect()
    }

    /// The props that callers pass and nothing reads.
    fn unread<'t>(&self, target: &'t Target, references: &[&Reference]) -> Vec<&'t Member> {
        let is_open = target.kind != Kind::Component
            || self.is_published(target)
            || self.variants.exported.contains(&target.name)
            || references.iter().any(|reference| reference.kind == ESCAPE);
        if is_open {
            return Vec::new();
        }
        let calls = references.iter().filter(|reference| reference.kind == CALL);
        let passed: HashSet<&String> = (calls.filter_map(|call| call.passes.as_ref()))
            .flat_map(|passes| &passes.names)
            .collect();
        let is_unread = |member: &&Member| {
            member.unread
                && passed.contains(&member.name)
                && !REACT_PROPS.contains(&member.name.as_str())
                && !self.variants.modules.contains(module_name(&member.file_name))
        };
        target.members.iter().filter(is_unread).collect()
    }

    fn row(&self, target: &Target, member: &Member, text: &Text) -> Result<Row, String> {
        let symbol = format!("{}.{}", target.name, member.name);
        let file = (self.files.get(member.file_name.as_str()))
            .ok_or_else(|| format!("{symbol} is declared in {}, a file nobody listed", member.file_name))?;
        let scopes = &TEXTS.scopes;
        let scope = if self.is_published(target) {
            &scopes.published
        } else {
            &scopes.private
        };
        let values = [
            ("name", symbol.as_str()),
            ("component", &target.name),
            ("prop", &member.name),
            ("scope", scope),
        ];
        let filled = fill(&text.found, &values);
        let mut row = Row::enforceable(&text.rule, &file.path, &symbol, filled.message)
            .symbol(&symbol)
            .line(member.line);
        row.allowed_form = filled.form;
        Ok(row)
    }

    fn rows(&self, target: &Target) -> Result<Vec<Row>, String> {
        let references: Vec<&Reference> = (target.refs.iter())
            .filter(|reference| self.counts(target, reference))
            .collect();
        let text = match target.kind {
            Kind::Component => &TEXTS.unused_prop,
            Kind::Function => &TEXTS.unused_option,
        };
        let unpassed = self.unpassed(target, &references).into_iter();
        let unread = self.unread(target, &references).into_iter().map(|member| {
            let mut row = self.row(target, member, &TEXTS.unread_prop)?;
            row.classification = Classification::Descriptive;
            Ok(row)
        });
        unpassed
            .map(|member| self.row(target, member, text))
            .chain(unread)
            .collect()
    }
}

pub fn rows(registry: &Registry, files: &[File], exceptions: &Exceptions) -> Result<Vec<Row>, String> {
    let has_components = registry.targets.iter().any(|target| target.kind == Kind::Component);
    let judge = Judge {
        files: files.iter().map(|file| (file.name, file)).collect(),
        variants: if has_components {
            Variants::of(files)
        } else {
            Variants::default()
        },
        cloned: &registry.cloned,
    };
    let found: Result<Vec<Vec<Row>>, String> = registry.targets.iter().map(|target| judge.rows(target)).collect();
    let mut ruled = RuleRows::new(exceptions, |_| false);
    let mut rows: Vec<Row> = (found?.into_iter().flatten())
        .filter_map(|row| ruled.row(row))
        .collect();
    rows.sort_by(|left, right| {
        locale_compare(&left.path, &right.path).then_with(|| locale_compare(&left.identity, &right.identity))
    });
    Ok(rows)
}
