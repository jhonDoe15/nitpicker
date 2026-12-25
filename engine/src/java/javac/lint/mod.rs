//! `_JavacLint` reports what `javac -Xlint:rawtypes,unchecked,deprecation,removal,cast` reports, with the categories
//! javac keeps on by default (`default_on`), from the type index instead of a compile, with javac's line and text. `@SuppressWarnings` is not honored, as in the lint compile, which blanks it.
//! Where an answer depends on a type or a member the engine does not work out, the file gets a `_HandBack` row that
//! names the categories left to javac. The cases and the warnings `javac` 21 gives for them are in
//! `tests/fixtures/javac-lint`, `tests/expected/javac-lint.json`.
mod cast;
mod default_on;
mod lombok;
mod overrides;
mod raw;
mod shown;
pub(crate) mod unchecked;
mod uses;

use crate::engine::source::{SourceFile, children, parent};
use crate::engine::{FileRule, Project, finding::Finding};
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{DEPRECATED_BY_TAG, DEPRECATED_FOR_REMOVAL, flag};
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, Resolver, enclosing_types};
use std::cell::RefCell;
use tree_sitter::Node;

pub struct JavacLint;

pub const DEPRECATION: &str = "deprecation";
pub const REMOVAL: &str = "removal";

impl FileRule for JavacLint {
    fn id(&self) -> &'static str {
        "_JavacLint"
    }
    fn needs_project(&self) -> bool {
        true
    }
    fn check(&self, _file: &SourceFile, _out: &mut Vec<Finding>) {}
    fn check_in(&self, file: &SourceFile, project: &Project, out: &mut Vec<Finding>) {
        let Some(project) = project.downcast_ref::<JavaProject>() else {
            return;
        };
        let scope = &FileScope::of(file);
        let resolver = &Resolver::guarding(&project.index, file, scope);
        let _parents = crate::engine::source::ParentTable::of(file.tree.root_node());
        let lint = Lint {
            index: &project.index,
            resolver,
            file,
            scope,
            found: RefCell::new(Vec::new()),
            handed: RefCell::new(Vec::new()),
        };
        raw::check(&lint);
        let all = [
            raw::RAWTYPES,
            cast::CAST,
            DEPRECATION,
            REMOVAL,
            unchecked::UNCHECKED,
            default_on::DEP_ANN,
            default_on::STRICTFP,
            default_on::lock_category(),
        ];
        if file.tree.root_node().has_error() {
            lint.hand_back(&all[1..], file.tree.root_node(), "the file does not parse");
        } else if let Some(annotation) = lombok::unmodelled(&lint).filter(|_| lint.index.lombok) {
            lint.hand_back(
                &all,
                annotation,
                "a Lombok annotation whose effect on the warnings is not modelled",
            );
        } else {
            cast::check(&lint);
            uses::check(&lint);
            overrides::check(&lint);
            unchecked::check(&lint);
            default_on::check(&lint);
        }
        let finding = |line: usize, rule: &str, message: String| Finding {
            file: file.path.clone(),
            line,
            column: 0,
            rule: rule.to_string(),
            message,
            symbol: None,
            priority: None,
            arguments: None,
            end: None,
        };
        out.extend(
            lint.found
                .take()
                .into_iter()
                .map(|(line, rule, message)| finding(line, rule, message)),
        );
        let handed = lint.handed.take();
        if !handed.is_empty() {
            out.push(Finding {
                column: 1,
                ..finding(1, "_HandBack", handed.join(","))
            });
        }
    }
}

/// What the parts of the rule share for one file.
pub struct Lint<'a> {
    pub index: &'a TypeIndex,
    pub resolver: &'a Resolver<'a>,
    pub file: &'a SourceFile,
    pub scope: &'a FileScope,
    found: RefCell<Vec<(usize, &'static str, String)>>,
    handed: RefCell<Vec<&'static str>>,
}

impl Lint<'_> {
    pub fn report(&self, line: usize, rule: &'static str, message: String) {
        self.found.borrow_mut().push((line, rule, message));
    }

    /// Leaves the categories to javac for this file, for what is at `node`.
    pub fn hand_back(&self, categories: &[&'static str], node: Node, why: &str) {
        if crate::engine::settings::debugging("javac-lint") {
            eprintln!(
                "javac-lint: {}:{} {why}: {}",
                self.file.path,
                Lint::line(node),
                self.file.text_of(node).lines().next().unwrap_or_default()
            );
        }
        let mut handed = self.handed.borrow_mut();
        for category in categories {
            if !handed.contains(category) {
                handed.push(category);
            }
        }
    }

    /// Whether the file is already left to javac for that category.
    pub fn handed(&self, category: &str) -> bool {
        self.handed.borrow().contains(&category)
    }

    pub fn line(node: Node) -> usize {
        node.start_position().row + 1
    }

    /// javac's check of a use of a deprecated symbol at `user`: nothing inside the same outermost class, a removal
    /// warning always, a deprecation warning unless a deprecated declaration holds the use.
    pub fn deprecated_use(
        &self,
        line: usize,
        user: Node,
        owner: &str,
        removal: bool,
        symbol: String,
        location: String,
    ) {
        if self.user_outermost_is(user, owner) {
            return;
        }
        self.warn(line, user, removal, symbol, location);
    }

    /// Reports a deprecated symbol as javac words it.
    pub fn warn(&self, line: usize, user: Node, removal: bool, symbol: String, location: String) {
        if removal {
            self.report(
                line,
                REMOVAL,
                format!("{symbol} in {location} has been deprecated and marked for removal"),
            );
        } else if !self.quiet(user) {
            self.report(line, DEPRECATION, format!("{symbol} in {location} has been deprecated"));
        }
    }

    /// Whether deprecation warnings are off at a node: it is, or is inside, a deprecated class, method, constructor,
    /// field or enum constant. Local variables and parameters do not count.
    pub fn quiet(&self, node: Node) -> bool {
        let mut current = Some(node);
        while let Some(at) = current {
            let declaration = matches!(
                at.kind(),
                "method_declaration"
                    | "constructor_declaration"
                    | "compact_constructor_declaration"
                    | "enum_constant"
                    | "annotation_type_element_declaration"
            ) || crate::java::types::scope::TYPE_DECLARATIONS.contains(&at.kind())
                || at.kind() == "field_declaration"
                || at.kind() == "constant_declaration";
            if declaration && crate::java::types::deprecation::deprecated(self.file, at) {
                return true;
            }
            current = parent(at);
        }
        false
    }

    /// The top-level class a class of the index belongs to.
    pub fn outermost(&self, class: &str) -> String {
        let package = self
            .index
            .get(class)
            .map(|info| info.package.clone())
            .unwrap_or_default();
        let rest = if package.is_empty() {
            class
        } else {
            class.strip_prefix(&format!("{package}.")).unwrap_or(class)
        };
        let top = rest.split('.').next().unwrap_or(rest);
        if package.is_empty() {
            top.to_string()
        } else {
            format!("{package}.{top}")
        }
    }

    fn user_outermost(&self, user: Node) -> Option<String> {
        enclosing_types(self.scope, user)
            .last()
            .map(|class| self.outermost(class))
    }

    pub fn user_outermost_is(&self, user: Node, owner: &str) -> bool {
        self.user_outermost(user)
            .is_some_and(|top| top == self.outermost(owner))
    }
}

/// Whether a symbol is deprecated, and then whether it is marked for removal.
pub fn status(flags: u32, annotations: &[String]) -> Option<bool> {
    let removal = annotations.iter().any(|name| name == DEPRECATED_FOR_REMOVAL);
    let deprecated =
        flags & flag::DEPRECATED != 0 || removal || annotations.iter().any(|name| name == DEPRECATED_BY_TAG);
    deprecated.then_some(removal)
}

/// A class and the names around it.
pub fn outward(class: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(class), |name| name.rsplit_once('.').map(|(outer, _)| outer))
}

/// The line of the `.` right before a node, or of the node when it has none.
pub fn dot_line(node: Node) -> usize {
    let mut current = node.prev_sibling();
    while let Some(before) = current {
        if before.kind() == "." {
            return Lint::line(before);
        }
        if !before.kind().ends_with("comment") && before.kind() != "type_arguments" {
            break;
        }
        current = before.prev_sibling();
    }
    Lint::line(node)
}

/// The classes that qualify an imported name: `Outer` in `import a.Outer.Nested;`, `import a.Outer.*;` or
/// `import static a.Outer.LIMIT;`. Before Java 9 javac also checks the class a single-type import names, and then
/// checks the classes around it twice.
fn import(lint: &Lint, node: Node) {
    let Some(name) = node
        .named_children(&mut node.walk())
        .find(|part| matches!(part.kind(), "scoped_identifier" | "identifier"))
    else {
        return;
    };
    let kinds: Vec<&str> = children(node).iter().map(|part| part.kind()).collect();
    let single = !kinds.contains(&"asterisk") && !kinds.contains(&"static");
    let early = lint.index.source_level < 9;
    let text: String = lint.file.text_of(name).split_whitespace().collect();
    let parts: Vec<&str> = text.split('.').collect();
    let checked = if kinds.contains(&"asterisk") || (single && early) {
        parts.len()
    } else {
        parts.len() - 1
    };
    for end in 1..=checked {
        let prefix = parts[..end].join(".");
        let Some(info) = lint.index.get(&prefix) else { continue };
        if lint.index.from_source(&prefix) && status(info.flags, &info.class_annotations).is_some() {
            lint.hand_back(
                uses::BOTH,
                node,
                "javac reads a source class's deprecation after imports only when its file comes first",
            );
            continue;
        }
        let times = if single && early && end < parts.len() { 2 } else { 1 };
        (0..times).for_each(|_| uses::class_use(lint, Lint::line(node), node, &prefix));
    }
}
