//! Whether a job changes stored rows, followed through the project's own classes.
use super::scene::Scene;
use super::switches::annotations;
use crate::engine::runner::parse;
use crate::engine::source::{SourceFile, walk};
use crate::java::Java;
use crate::java::fields::Fields;
use crate::java::types::index::simple_name;
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, Resolver};
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;
use tree_sitter::Node;

const MAX_METHODS: usize = 40;

pub static STORE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        "(?:Repository|Repo|Dao|DAO|JdbcTemplate|JdbcClient|JdbcOperations|EntityManager|DSLContext|MongoTemplate)$",
    )
    .expect("pattern")
});
static CHANGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        "^(?:save|delete|update|insert|remove|persist|merge|mark|claim|expire|release|purge|batchUpdate|increment|",
        "complete|cancel|lock|archive|close|set[A-Z])",
    ))
    .expect("pattern")
});

/// Code of a job that passes over what another run holds, so that a second run finds nothing to do.
static PASSES_OVER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i:\bskip[ _]?locked\b)|\bcompareAndSet\(\s*false|\btryLock\(\s*\)|\btryAcquire\(\s*\)|@SchedulerLock\b|",
        r"\bclaim\w*\(",
    ))
    .expect("pattern")
});
/// A row set to a state that keeps other runs off it: `setStatus(Status.PROCESSING)`.
static CLAIMS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?:\bset\w*\(\s*|[^=!<>]=\s*)[\w.]*"?\b(?:PROCESSING|IN_PROGRESS|CLAIMED|PUBLISHING|SENDING)\b"#)
        .expect("pattern")
});
static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)/\*.*?\*/|//[^\n]*").expect("pattern"));
/// What a query or a setter writes: `set e.status = ..`, `setStatus(..)`.
static WRITTEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i:\bset\s+(?:\w+\.)?(\w+)\s*=)|\bset([A-Z]\w*)\(").expect("pattern"));
/// A call after which a row is no longer one of those a job looks for.
static ENDS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("^(?:delete|remove|purge|mark|claim|expire|release|complete|cancel|archive|close|publish)")
        .expect("pattern")
});

/// A variable, field or parameter with its type: `EventRepository events;`.
static DECLARED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b([A-Z]\w*)(?:<[^;=()]*>)?\s+(\w+)\s*[;=,)]").expect("pattern"));

pub fn is_change(name: &str) -> bool {
    CHANGE.is_match(name)
}

/// The written type of a variable, field or parameter.
pub fn declared_type(file: &SourceFile, object: Node) -> Option<String> {
    let name = file.text_of(object).trim_start_matches("this.");
    let mut declared = DECLARED.captures_iter(&file.text);
    declared
        .find(|found| &found[2] == name)
        .map(|found| found[1].to_string())
}

/// The simple name of a receiver's type: the resolved one, or the written one when its library is not known.
fn receiver_type(resolver: &Resolver, object: Node) -> Option<String> {
    if let Some(kind) = resolver.type_of(object) {
        return Some(kind.name());
    }
    declared_type(resolver.file, object)
}

/// Reads that give every row, whatever a run did to it before, and calls that read none.
const NOT_CHOSEN: [&str; 7] = [
    "findAll",
    "findById",
    "getReferenceById",
    "save",
    "saveAll",
    "saveAndFlush",
    "flush",
];

/// What a job does to stored rows, itself and through what it calls.
pub struct Reach<'p> {
    project: &'p JavaProject,
    scene: &'p Scene,
    seen: HashSet<(String, String)>,
    pending: Vec<(String, String)>,
    /// The types the test replaces with mocks.
    mocked: HashSet<String>,
    /// Whether it asks a store for some of its rows.
    chooses: bool,
    changes: bool,
    /// Whether a change surely takes a row out of those it asks for: it deletes it or marks it.
    ends: bool,
    /// Whether it passes over what another run holds.
    passes_over: bool,
    /// Whether a row is set to a state that keeps other runs off, and whether the whole job is one transaction, in
    /// which no other run sees that.
    claims: bool,
    in_transaction: bool,
    /// The stores it asks or changes, by the simple name of their type.
    stores: HashSet<String>,
    /// How it asks for rows, in small letters: the names of the store's methods, their queries and arguments.
    asked: String,
    /// The columns it writes, in small letters.
    written: HashSet<String>,
    /// The text of the methods and of the stores they use.
    text: String,
}

impl<'p> Reach<'p> {
    pub fn of(
        project: &'p JavaProject,
        scene: &'p Scene,
        (class, method): (&str, &str),
        mocked: HashSet<String>,
    ) -> Reach<'p> {
        let mut reach = Reach {
            project,
            scene,
            mocked,
            seen: HashSet::new(),
            pending: Vec::new(),
            chooses: false,
            changes: false,
            ends: false,
            passes_over: false,
            claims: false,
            in_transaction: false,
            stores: HashSet::new(),
            asked: String::new(),
            written: HashSet::new(),
            text: String::new(),
        };
        if !reach.mocked.contains(simple_name(class)) {
            reach.add(class, method);
            reach.in_transaction = is_transaction(project, class, method);
        }
        while let Some((class, method)) = reach.pending.pop() {
            reach.read_method(&class, &method);
        }
        reach
    }

    /// Whether a second run finds other rows than the first one did.
    pub fn takes_rows(&self) -> bool {
        let leaves = self.ends || self.written.iter().any(|column| self.asked.contains(column));
        self.chooses && self.changes && leaves
    }

    /// Whether the job works on rows of the store that are in the state.
    pub fn takes_from(&self, store: &str, state: &str) -> bool {
        let mut words = self
            .text
            .split(|letter: char| !letter.is_alphanumeric() && letter != '_');
        self.stores.contains(store) && words.any(|word| word == state)
    }

    /// Whether a run finds nothing to do while another one works on the rows.
    pub fn passes_over(&self) -> bool {
        self.passes_over || self.claims && !self.in_transaction
    }

    fn add(&mut self, class: &str, method: &str) {
        let key = (class.to_string(), method.to_string());
        if self.seen.len() < MAX_METHODS && self.seen.insert(key.clone()) {
            self.pending.push(key);
        }
    }

    /// The class itself and the project's own implementations of it.
    fn forms(&self, kind: &str) -> Vec<String> {
        let forms = self
            .scene
            .implementations
            .get(simple_name(kind))
            .into_iter()
            .flatten()
            .cloned();
        std::iter::once(kind.to_string())
            .chain(forms)
            .filter(|class| self.project.sources.contains_key(class))
            .collect()
    }

    fn read_store(&mut self, kind: &str, name: &str, call: &str) {
        self.changes |= CHANGE.is_match(name);
        self.ends |= ENDS.is_match(name);
        self.stores.insert(simple_name(kind).to_string());
        if !NOT_CHOSEN.contains(&name) {
            self.chooses = true;
            self.asked.push_str(&call.to_lowercase());
        }
        if self.seen.insert((kind.to_string(), String::new())) {
            for path in self
                .forms(kind)
                .iter()
                .filter_map(|class| self.project.sources.get(class))
            {
                let text = std::fs::read_to_string(path).unwrap_or_default();
                self.text.push_str(&COMMENT.replace_all(&text, ""));
            }
        }
    }

    fn read_call(&mut self, resolver: &Resolver, class: &str, call: Node) {
        let Some(name) = call.field("name").map(|name| resolver.file.text_of(name)) else {
            return;
        };
        let Some(object) = call.field("object").filter(|object| object.kind() != "this") else {
            return self.add(class, name);
        };
        let kind = receiver_type(resolver, object).unwrap_or_default();
        if self.mocked.contains(simple_name(&kind)) {
            return;
        }
        if STORE.is_match(simple_name(&kind)) {
            self.read_store(&kind, name, resolver.file.text_of(call));
        }
        for form in self.forms(&kind) {
            let changes_row = CHANGE.is_match(name) && is_entity(&self.project.sources[&form]);
            self.changes |= changes_row;
            self.ends |= changes_row && ENDS.is_match(name);
            self.add(&form, name);
        }
    }

    fn read_text(&mut self, text: &str, of_store: bool) {
        self.passes_over |= PASSES_OVER.is_match(text);
        self.claims |= CLAIMS.is_match(text);
        for found in WRITTEN.captures_iter(text) {
            self.written.extend(
                found
                    .get(1)
                    .or(found.get(2))
                    .map(|column| column.as_str().to_lowercase()),
            );
        }
        if of_store {
            self.asked.push_str(&text.to_lowercase());
        }
        self.text.push_str(text);
    }

    fn read_method(&mut self, class: &str, method: &str) {
        let project = self.project;
        let Some(file) = project.sources.get(class).and_then(|path| parse(&path.into(), &Java)) else {
            return;
        };
        let scope = FileScope::of(&file);
        let resolver = Resolver::new(&project.index, &file, &scope);
        let mut bodies = Vec::new();
        walk(file.tree.root_node(), |node| {
            let named = node.kind() == "method_declaration"
                && node.field("name").is_some_and(|name| file.text_of(name) == method);
            if named {
                self.read_text(
                    &COMMENT.replace_all(file.text_of(node), ""),
                    STORE.is_match(simple_name(class)),
                );
                bodies.extend(node.field("body"));
            }
        });
        for body in bodies {
            walk(body, |node| {
                if node.kind() == "method_invocation" {
                    self.read_call(&resolver, class, node);
                }
            });
        }
    }
}

fn is_transaction(project: &JavaProject, class: &str, method: &str) -> bool {
    let Some(file) = project.sources.get(class).and_then(|path| parse(&path.into(), &Java)) else {
        return false;
    };
    let marked = |node: Node| annotations(&file, node).iter().any(|(name, _)| name == "Transactional");
    let mut found = false;
    walk(file.tree.root_node(), |node| {
        let named = |kind: &str, name: &str| {
            node.kind() == kind && node.field("name").is_some_and(|own| file.text_of(own) == name)
        };
        let is_job = named("method_declaration", method) || named("class_declaration", simple_name(class));
        found |= is_job && marked(node);
    });
    found
}

fn is_entity(path: &str) -> bool {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    ["@Entity", "@Document", "@Table"]
        .iter()
        .any(|mark| text.contains(mark))
}

const TYPES: [&str; 3] = [
    "class_declaration",
    "interface_declaration",
    "annotation_type_declaration",
];

/// The declaration in a file of the class, interface or annotation with the simple name of `class`.
pub fn declaration<'t>(file: &'t SourceFile, class: &str) -> Option<Node<'t>> {
    let mut found = None;
    walk(file.tree.root_node(), |node| {
        let named = TYPES.contains(&node.kind())
            && node
                .field("name")
                .is_some_and(|name| file.text_of(name) == simple_name(class));
        if named && found.is_none() {
            found = Some(node);
        }
    });
    found
}
