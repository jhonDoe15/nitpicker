//! A test class that starts the whole application, with everything its base classes and own annotations add.
mod checks;
pub mod evidence;
mod rows;

use super::scene::Scene;
use super::stores::declaration;
use super::switches::annotations;
use crate::engine::runner::parse;
use crate::engine::source::{SourceFile, Up, walk};
use crate::java::Java;
use crate::java::fields::Fields;
use crate::java::types::index::simple_name;
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, Resolver};
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;
use tree_sitter::Node;

const MAX_FILES: usize = 60;

/// Annotations that load chosen classes, roll the test back in a transaction no other thread sees, or skip it.
const NOT_SHARED: [&str; 5] = [
    "Transactional",
    "ContextConfiguration",
    "SpringJUnitConfig",
    "ContextHierarchy",
    "Disabled",
];

static OWN_CONTEXT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"@(?:[\w.]+\.)?(?:Configuration|SpringBootApplication|SpringBootConfiguration)\b|\bConfigurableApplicationContext\b").expect("pattern")
});
static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b[A-Z]\w*").expect("pattern"));
static MOCKED_FIELD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"@(?:[\w.]+\.)?(?:MockBean|MockitoBean)\b(?:\([^)]*\))?\s+",
        r"(?:(?:private|protected|public|final|@[\w.]+(?:\([^)]*\))?)\s+)*(?:[a-z]\w*\.)*([A-Z]\w*)",
    ))
    .expect("pattern")
});
/// `EventRepository events = mock();`
static MOCKED_VARIABLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b([A-Z]\w*)(?:<[^;=()]*>)?\s+\w+\s*=\s*(?:[\w.]+\.)?(?:mock|spy)\(").expect("pattern")
});
/// A constant in the settings of the test: `properties = Keys.OFF`.
static NAMED_VALUE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""[^"]*"|\b([A-Z]\w*)\.[A-Z_]\w*"#).expect("pattern"));
/// Code that sets what the test's own thread sees and a timer's does not: `TenantContext.setTenant("a")`.
static OWN_THREAD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b\w*(?:Tenant|ThreadLocal)\w*\.set\w*\(").expect("pattern"));
static MOCKED_TYPES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:@(?:[\w.]+\.)?(?:(?:MockBeans?|MockitoBeans?))|\bmock)\(([^;]*?)\)").expect("pattern")
});
static CLASS_LITERAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(\w+)\.class\b").expect("pattern"));

#[derive(Default)]
pub struct ContextTest {
    /// The text of the class's file, its base classes and interfaces and the annotations it carries.
    pub text: String,
    pub paths: Vec<String>,
    starts: bool,
    /// Whether the test may run without the application's timers or without rows that they see.
    unclear: bool,
    /// The text of the annotations, which may set properties.
    settings: String,
    pending: Vec<String>,
}

impl ContextTest {
    fn read_annotations(&mut self, project: &JavaProject, resolver: &Resolver, class: Node) {
        for (name, node) in annotations(resolver.file, class) {
            let written = resolver.file.text_of(node);
            self.starts |= name == "SpringBootTest";
            self.unclear |= NOT_SHARED.contains(&name.as_str());
            self.unclear |= name == "SpringBootTest" && written.contains("classes");
            self.unclear |= name.starts_with("Disabled") || name.starts_with("Enabled") || name == "Ignore";
            self.settings.push_str(written);
            self.pending.extend(
                resolver
                    .class_name(class, &name)
                    .filter(|own| project.sources.contains_key(own)),
            );
        }
    }

    /// Reads a class, and notes its bases and own annotations for later; a base that a library declares may do
    /// anything.
    fn read_class(&mut self, project: &JavaProject, file: &SourceFile, class: Node) {
        let scope = FileScope::of(file);
        let resolver = Resolver::new(&project.index, file, &scope);
        self.text.push_str(&file.text);
        self.text.push('\n');
        self.paths.push(file.path.clone());
        self.read_annotations(project, &resolver, class);
        let bases = ["superclass", "interfaces"]
            .iter()
            .filter_map(|field| class.field(field));
        for base in bases.flat_map(|bases| base_names(file, bases)) {
            match resolver
                .class_name(class, &base)
                .filter(|name| project.sources.contains_key(name))
            {
                Some(name) => self.pending.push(name),
                None => self.unclear = true,
            }
        }
    }

    /// The test, when it surely starts the whole application and shares its rows with other threads.
    pub fn of(project: &JavaProject, file: &SourceFile, class: Node) -> Option<ContextTest> {
        let mut test = ContextTest::default();
        let mut seen = HashSet::new();
        test.read_class(project, file, class);
        while let Some(name) = test.pending.pop().filter(|_| !test.unclear) {
            if seen.insert(name.clone()) {
                let source = parse(&project.sources.get(&name)?.into(), &Java)?;
                test.read_class(project, &source, declaration(&source, &name)?);
            }
        }
        let own = OWN_CONTEXT.is_match(&test.text) || OWN_THREAD.is_match(&test.text);
        (test.starts && !test.unclear && !own).then_some(test)
    }

    /// Adds the text of every test source that the test names, itself or through another one; `None` when they are
    /// too many to tell what they do to the context.
    pub fn with_named_sources(mut self, scene: &Scene) -> Option<ContextTest> {
        let mut constants = NAMED_VALUE
            .captures_iter(&self.settings)
            .filter_map(|found| found.get(1));
        if constants.any(|class| class.as_str() != "WebEnvironment" && !scene.tests.contains_key(class.as_str())) {
            return None;
        }
        let mut known: HashSet<String> = self.paths.iter().cloned().collect();
        let mut pending = vec![self.text.clone()];
        while let Some(text) = pending.pop() {
            let named: HashSet<&str> = WORD.find_iter(&text).map(|word| word.as_str()).collect();
            let mut paths: Vec<&String> = named
                .iter()
                .filter_map(|word| scene.tests.get(*word))
                .flatten()
                .collect();
            paths.sort();
            for path in paths {
                if !known.insert(path.clone()) {
                    continue;
                }
                if known.len() > MAX_FILES {
                    return None;
                }
                let text = std::fs::read_to_string(path).ok()?;
                self.text.push_str(&text);
                self.text.push('\n');
                pending.push(text);
            }
        }
        Some(self)
    }

    /// The simple names of the types that a mock may stand for in the context.
    pub fn mocked(&self) -> HashSet<String> {
        let fields = MOCKED_FIELD.captures_iter(&self.text).map(|found| found[1].to_string());
        let written = MOCKED_TYPES.captures_iter(&self.text).filter_map(|found| found.get(1));
        let types = written.flat_map(|found| CLASS_LITERAL.captures_iter(found.as_str()));
        let variables = MOCKED_VARIABLE
            .captures_iter(&self.text)
            .map(|found| found[1].to_string());
        fields
            .chain(variables)
            .chain(types.map(|found| found[1].to_string()))
            .collect()
    }
}

fn base_names(file: &SourceFile, bases: Node) -> Vec<String> {
    let mut found = Vec::new();
    walk(bases, |node| {
        let direct = node
            .up()
            .is_some_and(|outer| matches!(outer.kind(), "superclass" | "type_list"));
        if direct && node.is_named() && node.kind() != "type_list" {
            let name = file.text_of(node).split('<').next().unwrap_or_default();
            found.push(simple_name(name.trim()).to_string());
        }
    });
    found
}
