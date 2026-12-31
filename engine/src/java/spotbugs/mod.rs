//! SpotBugs bug patterns rebuilt for the engine from the documented meaning of each pattern and from what
//! SpotBugs 4.9.8 reports on test code: same pattern name, line and message, read from source instead of class files.
mod assign;
mod attributes;
mod calendars;
mod calls;
mod casts;
mod catches;
mod circuit;
mod classes;
mod comparators;
mod compare;
mod concurrent;
mod constructors;
mod cookies;
mod crypto;
mod dead;
mod declared;
mod dumb;
mod equality;
mod expose;
mod exposure;
mod fields;
mod floats;
mod flow;
mod folds;
pub(super) mod formats;
pub mod halts;
mod handled;
mod handlers;
mod held;
mod idioms;
mod inconsistent;
mod known;
mod locals;
mod lombok;
mod methods;
mod misused;
mod mutable;
mod names;
mod naming;
mod nulls;
mod observed;
mod order;
pub mod place;
mod practice;
mod puzzlers;
mod resources;
mod returns;
mod sequence;
mod serial;
mod statements;
mod static_fields;
mod stored_anywhere;
mod stores;
mod suppression;
mod tail;
mod taint;
mod threads;
mod tls;
mod values;
mod xml;

pub(crate) use statements::random::words;

use super::helpers::under_any;
use super::types::project::JavaProject;
use super::types::scope::{FileScope, Resolver, TYPE_DECLARATIONS};
use crate::engine::source::{ParentTable, SourceFile, children, walk};
use crate::engine::{FileRule, Project, finding::Finding};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

/// Whether the detectors drop the false positives the engine departs from SpotBugs for (#3900); off with
/// `--spotbugs-exact`, which parity checks use to compare with what SpotBugs reports.
pub fn hardened() -> bool {
    !crate::engine::settings::on("--spotbugs-exact")
}

/// What a detector gets: the file, its types and a place to report.
pub struct Context<'a> {
    pub resolver: &'a Resolver<'a>,
    pub project: &'a JavaProject,
    /// What the methods of other files of the run do with null.
    pub elsewhere: &'a nulls::Elsewhere,
    pub file: &'a SourceFile,
    /// Every class declared in the file, by name.
    pub classes: HashMap<String, Node<'a>>,
    /// Findings that hang on what the whole run stores in a field.
    waiting: RefCell<Vec<known::Waiting>>,
    pub memo: observed::Memo<'a>,
    /// The value javac folds each operator asked about to.
    folds: folds::Memo,
    /// Classes whose `Class` object the project's code names anywhere.
    pub literals: &'a HashSet<String>,
    pub volatiles: &'a HashSet<(String, String)>,
    pub numbers: &'a HashMap<String, Option<i64>>,
    line_starts: Vec<usize>,
    selected: Option<Vec<String>>,
    out: RefCell<Vec<Finding>>,
    /// The annotated member and local classes of the file and their methods (`suppression`).
    reaches: std::cell::OnceCell<Vec<suppression::Reach<'a>>>,
    deprecated_import: std::cell::OnceCell<bool>,
    /// The names the compiler makes up for lambdas and anonymous classes, worked out once.
    compiled: std::cell::OnceCell<crate::java::javac::Names<'a>>,
    /// The values the file stores into each field, `None` for a value no one can follow, worked out once.
    pub field_stores: std::cell::OnceCell<HashMap<(String, String), Vec<Option<Node<'a>>>>>,
    /// The scopes of the file's local variables, built once.
    pub scopes: std::cell::OnceCell<crate::java::javac::locals::Scopes<'a>>,
    /// SE_BAD_FIELD findings that wait for the classes the whole run knows.
    pub serial: RefCell<Vec<serial::Pending>>,
    /// Exposure findings of record components, kept until every construction of the records is read.
    recorded: RefCell<Vec<(exposure::Component, Finding)>>,
    /// The classes of the file that cannot be hashed, and the signatures that hash a class.
    hashing: RefCell<equality::unhashable::Noted>,
    /// SE_COMPARATOR_SHOULD_BE_SERIALIZABLE findings waiting for the classes the whole run knows.
    pub comparators: RefCell<Vec<(Finding, Vec<String>)>>,
    /// UC_USELESS_OBJECT findings on objects of classes of the run, waiting for what their methods do (`locals`).
    pub useless: RefCell<Vec<(returns::Wait, Finding)>>,
    /// PREDICTABLE_RANDOM findings waiting for a caller in the run that keeps the numbers as a secret (`statements`).
    pub random: RefCell<Vec<(Vec<(String, String)>, Finding)>>,
    /// What the static initializers of the file's classes need of other classes (`sequence::circular`).
    pub starts: RefCell<Vec<sequence::circular::Start>>,
    /// Whether each method of the file asked about never returns normally, and those being worked out (`halts`).
    halting: RefCell<HashMap<halts::Key, bool>>,
    proving: RefCell<Vec<halts::Key>>,
}

impl<'a> Context<'a> {
    /// The context of a file, with its type declarations and the bodies of its anonymous classes.
    pub fn of(
        resolver: &'a Resolver<'a>,
        project: &'a JavaProject,
        elsewhere: &'a nulls::Elsewhere,
        selected: Option<Vec<String>>,
    ) -> (Self, Vec<Node<'a>>) {
        let file = resolver.file;
        let line_starts = std::iter::once(0)
            .chain(
                file.text
                    .bytes()
                    .enumerate()
                    .filter(|(_, byte)| *byte == b'\n')
                    .map(|(at, _)| at + 1),
            )
            .collect();
        let mut declared = Vec::new();
        walk(file.tree.root_node(), |node| {
            let unnamed = matches!(node.kind(), "object_creation_expression" | "enum_constant")
                && children(node).iter().any(|part| part.kind() == "class_body");
            if TYPE_DECLARATIONS.contains(&node.kind()) || unnamed {
                declared.push(node);
            }
        });
        let classes = declared
            .iter()
            .filter_map(|node| Some((resolver.scope.names.get(&node.id())?.clone(), *node)))
            .collect();
        let context = Context {
            resolver,
            project,
            elsewhere,
            file,
            classes,
            waiting: RefCell::new(Vec::new()),
            memo: observed::Memo::default(),
            folds: folds::Memo::default(),
            literals: &project.literals,
            volatiles: &project.volatiles,
            numbers: &project.numbers,
            line_starts,
            selected,
            out: RefCell::new(Vec::new()),
            reaches: std::cell::OnceCell::new(),
            deprecated_import: std::cell::OnceCell::new(),
            compiled: std::cell::OnceCell::new(),
            field_stores: std::cell::OnceCell::new(),
            scopes: std::cell::OnceCell::new(),
            serial: RefCell::new(Vec::new()),
            recorded: RefCell::new(Vec::new()),
            hashing: RefCell::default(),
            comparators: RefCell::new(Vec::new()),
            useless: RefCell::new(Vec::new()),
            random: RefCell::new(Vec::new()),
            starts: RefCell::default(),
            halting: RefCell::default(),
            proving: RefCell::default(),
        };
        (context, declared)
    }

    /// Whether a run restricted to some patterns asks for one of these.
    pub fn wants(&self, patterns: &[&str]) -> bool {
        self.selected
            .as_ref()
            .is_none_or(|names| names.iter().any(|name| patterns.contains(&name.as_str())))
    }
    pub fn compiled(&self) -> &crate::java::javac::Names<'a> {
        self.compiled
            .get_or_init(|| crate::java::javac::Names::of(self.resolver, self.file.tree.root_node()))
    }

    /// Reports a pattern with the name SpotBugs gives its place, such as the variable a method stores.
    pub fn report_named(&self, pattern: &'static str, at: Node, line: usize, message: String, symbol: String) {
        let found = self.finding(pattern, at, line, message).map(|finding| Finding {
            symbol: Some(symbol),
            ..finding
        });
        self.out.borrow_mut().extend(found);
    }
    /// Reports a pattern for a field a method of the class `from` hands out, once the run tells that the field is
    /// exposed. `changeable` says whether the declared type of the field can be changed.
    pub fn report_exposed(
        &self,
        pattern: &'static str,
        at: Node,
        line: usize,
        message: String,
        key: known::Key,
        from: &str,
        changeable: bool,
    ) {
        let Some(finding) = self.finding(pattern, at, line, message) else {
            return;
        };
        self.waiting.borrow_mut().push(known::Waiting {
            finding,
            key,
            from: from.to_string(),
            changeable,
        });
    }
    /// Reports a pattern with SpotBugs' priority and the place its SARIF report names: `kind:name`, see `place`.
    pub fn report_placed(
        &self,
        pattern: &'static str,
        at: Node,
        line: usize,
        message: String,
        place: String,
        priority: u8,
    ) {
        let found = self.finding(pattern, at, line, message).map(|finding| Finding {
            symbol: Some(place),
            priority: Some(priority),
            ..finding
        });
        self.out.borrow_mut().extend(found);
    }
    /// Reports a pattern as `report_placed` does, with the values SpotBugs lists with its message.
    pub fn report_listed(
        &self,
        pattern: &'static str,
        at: Node,
        line: usize,
        message: String,
        place: String,
        priority: u8,
        arguments: Vec<String>,
    ) {
        let found = self.finding(pattern, at, line, message).map(|finding| Finding {
            symbol: Some(place),
            priority: Some(priority),
            arguments: Some(arguments),
            ..finding
        });
        self.out.borrow_mut().extend(found);
    }
    /// A finding as `report_listed` makes it, kept back for the caller to decide its priority later.
    pub fn finding_listed(
        &self,
        pattern: &'static str,
        at: Node,
        line: usize,
        message: String,
        place: String,
        arguments: Vec<String>,
    ) -> Option<Finding> {
        self.finding(pattern, at, line, message).map(|finding| Finding {
            symbol: Some(place),
            arguments: Some(arguments),
            ..finding
        })
    }
    /// Adds a finding made with `finding_listed`.
    pub fn push(&self, finding: Finding) {
        self.out.borrow_mut().push(finding);
    }
    fn finding(&self, pattern: &'static str, at: Node, line: usize, message: String) -> Option<Finding> {
        if self
            .selected
            .as_ref()
            .is_some_and(|names| !names.iter().any(|name| name == pattern))
            || self.suppressed(pattern, at)
        {
            return None;
        }
        Some(Finding {
            file: self.file.path.clone(),
            line,
            column: 1,
            rule: pattern.to_string(),
            message,
            symbol: None,
            priority: None,
            arguments: None,
            end: None,
        })
    }
    /// The line of a byte offset, from one.
    pub fn line_at(&self, offset: usize) -> usize {
        self.line_starts.partition_point(|start| *start <= offset)
    }
    pub fn line(&self, node: Node) -> usize {
        self.line_at(node.start_byte())
    }
    pub fn text(&self, node: Node) -> &str {
        self.file.text_of(node)
    }
}

/// A detector looks at one class, enum, record or interface declaration at a time, or at the `new` expression or
/// enum constant that carries the body of an anonymous class.
type Detector = for<'a> fn(&Context<'a>, Node<'a>);

const DETECTORS: &[Detector] = &[
    expose::exposed_representation as Detector,
    constructors::constructor_throw as Detector,
    statements::statements as Detector,
    classes::class_shape as Detector,
    methods::methods as Detector,
    methods::method_patterns as Detector,
    attributes::should_be_static as Detector,
    dead::dead_stores as Detector,
    locals::locals as Detector,
    casts::casts as Detector,
    threads::threads as Detector,
    concurrent::concurrent as Detector,
    idioms::idioms as Detector,
    naming::naming as Detector,
    sequence::sequence as Detector,
    dumb::dumb as Detector,
    tail::tail as Detector,
    assign::assignments as Detector,
    calendars::calendars as Detector,
    circuit::circuits as Detector,
    comparators::comparators as Detector,
    declared::declared as Detector,
    static_fields::static_fields as Detector,
];

pub fn patterns() -> impl Iterator<Item = &'static str> {
    include_str!("patterns.txt").lines().filter(|line| !line.is_empty())
}

#[derive(Default)]
pub struct SpotBugs {
    known: known::Known,
    elsewhere: nulls::Elsewhere,
    serial: serial::Serial,
    attributes: attributes::Attributes,
    taint: taint::Derived,
    effects: returns::Effects,
    floats: floats::Floats,
    crypto: crypto::summary::Fields,
    sync: inconsistent::Sync,
    secrets: statements::random::Secrets,
    records: exposure::Records,
    unhashable: equality::unhashable::Unhashable,
    equalities: compare::calls::report::Equalities,
    circles: sequence::circular::Circles,
}

impl FileRule for SpotBugs {
    fn id(&self) -> &'static str {
        "_SpotBugs"
    }
    fn needs_project(&self) -> bool {
        true
    }
    fn prepare(&self, project: &Project) {
        if let Some(project) = project.downcast_ref::<JavaProject>() {
            stored_anywhere::prepare(project, &self.elsewhere);
        }
    }
    fn check(&self, _file: &SourceFile, _out: &mut Vec<Finding>) {}
    /// Files under `--spotbugs-context-roots` (generated sources) are what SpotBugs reads as aux classes: parsed, typed
    /// and summarized for what their methods do, but not checked. The hardened engine takes a field they store into as
    /// written; no other pattern counts their reads and writes.
    fn check_in(&self, file: &SourceFile, project: &Project, out: &mut Vec<Finding>) {
        let Some(project) = project.downcast_ref::<JavaProject>() else {
            return;
        };
        let scope = &FileScope::of(file);
        let resolver = &Resolver::guarding(&project.index, file, scope);
        let _parents = ParentTable::of(file.tree.root_node());
        let selected = crate::java::selection::of(&project.request, "_SpotBugs");
        let (context, declared) = Context::of(resolver, project, &self.elsewhere, selected);
        if under_any(&file.path, &project.request.paths("--spotbugs-context-roots")) {
            self.effects.note(returns::summaries(&context, false));
            self.effects.note_quiet(returns::summaries(&context, true));
            if context.wants(&[locals::USELESS]) {
                self.effects.note_selfish(returns::selfish_summaries(&context));
            }
            self.records.note(exposure::gather(&context), Vec::new());
            if hardened() && context.wants(attributes::PATTERNS) {
                let names = self.attributes.names(&project.index, &project.sources);
                self.attributes.note_given(attributes::gather(&context, names));
            }
            return;
        }
        let audited = project.request.paths("--spotbugs-audit-classes");
        if !audited.is_empty() {
            out.extend(crate::java::errorprone::processor_audit::rewritten_findings(
                file,
                scope,
                &audited,
                &project.index,
            ));
        }
        for node in &declared {
            for detector in DETECTORS {
                detector(&context, *node);
            }
        }
        compare::ref_comparisons(&context, &self.equalities);
        returns::returns(&context, &self.effects);
        formats::formats(&context);
        assign::comparisons(&context, &declared, &self.effects);
        catches::catches(&context);
        catches::ignored::ignored(&context);
        resources::resources(&context);
        values::values(&context, &declared);
        nulls::null_dereference(&context, &declared);
        taint::injections(&context, &declared, &self.taint);
        serial::deserialization::deserialization(&context, &declared);
        taint::redos(&context);
        xml::saml::saml(&context);
        taint::hashes(&context, &declared);
        floats::floats(&context, &declared, &self.floats);
        crypto::crypto(&context, &declared, &self.crypto);
        tls::tls(&context, &declared);
        misused::misused(&context, &declared);
        handled::handled(&context, &declared);
        practice::practice(&context, &declared);
        cookies::cookies(&context, &declared);
        xml::xml(&context, &declared);
        inconsistent::gather(&context, &self.sync);
        if hardened() && context.wants(&["PREDICTABLE_RANDOM", statements::random::SCALA_RULE]) {
            self.secrets.note(&context, context.random.take());
        }
        if context.wants(&[locals::USELESS]) {
            self.effects.note(returns::summaries(&context, false));
            self.effects.note_selfish(returns::selfish_summaries(&context));
            self.effects.wait(context.useless.take());
        }
        self.records.note(exposure::gather(&context), context.recorded.take());
        if context.wants(equality::unhashable::PATTERNS) {
            equality::unhashable::gather(&context, &self.unhashable);
        }
        self.known
            .note(calls::gather(&context), known::gather(&context), context.waiting.take());
        if context.wants(attributes::PATTERNS) {
            let names = self.attributes.names(&project.index, &project.sources);
            self.attributes.note(attributes::gather(&context, names));
        }
        if context.wants(&["SE_BAD_FIELD", "SE_COMPARATOR_SHOULD_BE_SERIALIZABLE"]) {
            self.serial.note(serial::referenced(&context), context.serial.take());
            self.serial.note_comparators(context.comparators.take());
        }
        self.circles.note(context.starts.take());
        out.append(&mut context.out.into_inner());
    }
    fn finish(&self, project: &Project, out: &mut Vec<Finding>) {
        if let Some(project) = project.downcast_ref::<JavaProject>() {
            self.known.settle(&project.index, out);
            self.serial.settle(project, out);
            self.attributes
                .settle(project, || self.known.visits(&project.index), out);
            self.taint.settle(project, &self.elsewhere, out);
            self.effects.settle(project, out);
            self.floats.settle(out);
            self.crypto.settle(out);
            self.sync.settle(&self.known.visits(&project.index), out);
            self.secrets.settle(out);
            self.records.settle(out);
            self.equalities.settle(out);
            self.unhashable.settle(|| self.known.visits(&project.index), out);
            self.circles.settle(out);
        }
    }
}
