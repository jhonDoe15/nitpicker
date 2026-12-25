//! `java-design-facts --out <file> --project <dir> --files <list>`: the `modules` and `types` of the design facts
//! `languages/java/gradle/design` (`DesignFacts.java`) writes, from the tree-sitter tree, without a JVM. The list
//! holds one project-relative path per line, as the JVM program reads it. The output is the header every engine
//! output starts with, then `modules` and `types`; `tests/design_facts.rs` holds it to what the JVM program wrote for
//! the design fixtures. The `callables` array stays with the JVM program for now.
//!
//! Left out because no `modules` or `types` field reads it: the getters Lombok adds (`Lombok.addGetters`, with
//! `Lombok.disabledBy` that gates them) and the record accessors (`Prepare.addRecordAccessors`) are trivial methods,
//! which `behaves` skips, and the compact-constructor parameters (`TypeInfo.readMethod`) belong to a constructor,
//! which `behaves` skips too. Exit status 3 (reason on stderr) means "leave this to the JVM program": a file the
//! grammar rejects.
mod launch;
use super::helpers::{has_modifier, modifiers};
use super::structure::compact;
use crate::engine::source::{SourceFile, children, named_children, unparenthesized};
use crate::engine::{Language, report};
use crate::java::Java;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet, VecDeque};
use tree_sitter::Node;

const LEAVE_TO_JVM: i32 = 3;
const MAX_REPORTED_ERRORS: usize = 5;
const PASS: &str = "java-design-facts";

/// `Mutability.CREATED`: the collection and buffer classes whose `new` makes a fresh, mutable object.
const CREATED: &[&str] = &[
    "ArrayList",
    "LinkedList",
    "HashMap",
    "LinkedHashMap",
    "TreeMap",
    "HashSet",
    "LinkedHashSet",
    "TreeSet",
    "ArrayDeque",
    "PriorityQueue",
    "Stack",
    "Vector",
    "Hashtable",
    "IdentityHashMap",
    "WeakHashMap",
    "EnumMap",
    "ConcurrentHashMap",
    "ConcurrentLinkedQueue",
    "ConcurrentLinkedDeque",
    "CopyOnWriteArrayList",
    "CopyOnWriteArraySet",
    "ConcurrentSkipListMap",
    "ConcurrentSkipListSet",
    "LinkedBlockingQueue",
    "ArrayBlockingQueue",
    "LinkedBlockingDeque",
    "StringBuilder",
    "StringBuffer",
    "BitSet",
    "Properties",
];

/// The `Lombok.REPLACING` annotations: a class carrying one has setters or constructors that replace its fields.
const REPLACING: &[&str] = &["Setter", "AllArgsConstructor", "Builder", "With", "Data"];

fn leave(reason: &str) -> ! {
    crate::engine::stop::stop(LEAVE_TO_JVM, &format!("nitpicker-engine {PASS}: {reason}"))
}

pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new(PASS, args);
    let (mut out, mut project, mut files) = (None, None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--out" => out = Some(arguments.value("--out")),
            "--project" => project = Some(arguments.value("--project")),
            "--files" => files = Some(arguments.value("--files")),
            _ => arguments.unknown(&argument),
        }
    }
    let out = arguments.required(out, "--out");
    let project = arguments.required(project, "--project");
    let list = arguments.required(files, "--files");
    let project =
        std::path::absolute(&project).unwrap_or_else(|problem| leave(&format!("cannot resolve {project}: {problem}")));
    let listed = crate::cli::args::read(&list);
    let names: Vec<String> = listed
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.replace('\\', "/"))
        .collect();
    let mut sources: Vec<SourceFile> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    for relative in &names {
        let path = project.join(relative);
        let Some(file) = crate::engine::runner::parse(&path, &Java) else {
            errors.push(format!("{relative}: cannot read or parse"));
            continue;
        };
        if Java.broken(&file) {
            errors.push(format!("{relative}: syntax error"));
            continue;
        }
        if !crate::engine::guard::within_limit(&file.tree) {
            errors.push(format!("{relative}: {}", crate::engine::guard::TOO_DEEP));
            continue;
        }
        sources.push(file);
    }
    if !errors.is_empty() {
        leave_with(&errors);
    }
    let mut units = Vec::new();
    for (file, relative) in sources.iter().zip(&names) {
        match crate::engine::guard::file(PASS, relative, || read_unit(file, relative)) {
            Ok(unit) => units.push(unit),
            Err(reason) => {
                errors.push(format!("{relative}: {reason}"));
                units.push(Unit {
                    file: relative.clone(),
                    ..Unit::default()
                });
            }
        }
    }
    if !errors.is_empty() {
        leave_with(&errors);
    }
    let mut design = Project {
        sources: &sources,
        units,
        types: Vec::new(),
        by_fqn: HashMap::new(),
    };
    for (at, relative) in names.iter().enumerate() {
        if let Err(reason) = crate::engine::guard::file(PASS, relative, || design.register_unit(at)) {
            errors.push(format!("{relative}: {reason}"));
        }
    }
    if !errors.is_empty() {
        leave_with(&errors);
    }
    let (modules, types) = match crate::engine::guard::file(PASS, "the project", || design.facts()) {
        Ok(facts) => facts,
        Err(reason) => leave(&format!("the project: {reason}")),
    };
    let output = report::facts(PASS, Vec::new(), json!({ "modules": modules, "types": types }));
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}

fn leave_with(errors: &[String]) -> ! {
    let shown: Vec<&str> = errors.iter().take(MAX_REPORTED_ERRORS).map(String::as_str).collect();
    leave(&format!("could not parse the sources:\n{}", shown.join("\n")))
}

// ---- tree helpers ----

fn is_comment(node: Node) -> bool {
    matches!(node.kind(), "line_comment" | "block_comment")
}

/// The named children of a node but its comments.
fn parts<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    named_children(node)
        .into_iter()
        .filter(|child| !is_comment(*child))
        .collect()
}

/// The statements of a block, `;` included: javac's `BlockTree.getStatements`.
fn statements<'t>(block: Node<'t>) -> Vec<Node<'t>> {
    children(block)
        .into_iter()
        .filter(|child| !is_comment(*child) && !matches!(child.kind(), "{" | "}"))
        .collect()
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Class,
    Interface,
    Enum,
    Record,
    Annotation,
}

/// The `ClassTree.getKind` of a type declaration node.
fn type_kind(node_kind: &str) -> Option<Kind> {
    match node_kind {
        "class_declaration" => Some(Kind::Class),
        "interface_declaration" => Some(Kind::Interface),
        "enum_declaration" => Some(Kind::Enum),
        "record_declaration" => Some(Kind::Record),
        "annotation_type_declaration" => Some(Kind::Annotation),
        _ => None,
    }
}

/// The members of a type body in source order: an enum's constants, then what follows its `;`.
fn body_members<'t>(body: Node<'t>) -> Vec<Node<'t>> {
    let mut members = Vec::new();
    for child in parts(body) {
        if child.kind() == "enum_body_declarations" {
            members.extend(parts(child));
        } else {
            members.push(child);
        }
    }
    members
}

/// The name node of a record component, `formal_parameter` or `spread_parameter`.
fn component_name<'t>(component: Node<'t>) -> Option<Node<'t>> {
    match component.kind() {
        "formal_parameter" => component.child_by_field_name("name"),
        "spread_parameter" => children(component)
            .into_iter()
            .find(|part| part.kind() == "variable_declarator")
            .and_then(|declarator| declarator.child_by_field_name("name")),
        _ => None,
    }
}

/// The type expression under a generic or annotated type: `Names.rawType`.
fn raw_type<'t>(node: Node<'t>) -> Node<'t> {
    let mut current = node;
    loop {
        let inner = match current.kind() {
            "generic_type" => parts(current).into_iter().next(),
            "annotated_type" => parts(current)
                .into_iter()
                .find(|part| !matches!(part.kind(), "annotation" | "marker_annotation")),
            _ => None,
        };
        match inner {
            Some(inner) => current = inner,
            None => return current,
        }
    }
}

/// `Names.segments`: the names of a dotted type or name, or nothing when it is not a chain of identifiers.
fn segments(file: &SourceFile, node: Node) -> Option<Vec<String>> {
    let mut found = Vec::new();
    let mut current = node;
    loop {
        match current.kind() {
            "type_identifier" | "identifier" => {
                found.push(file.text_of(current).to_string());
                found.reverse();
                return Some(found);
            }
            "scoped_type_identifier" | "scoped_identifier" => {
                let items: Vec<Node> = parts(current)
                    .into_iter()
                    .filter(|part| !matches!(part.kind(), "annotation" | "marker_annotation"))
                    .collect();
                if items.len() < 2 {
                    return None;
                }
                found.push(file.text_of(items[items.len() - 1]).to_string());
                current = raw_type(items[0]);
            }
            _ => return None,
        }
    }
}

/// The annotations among the modifiers of a declaration.
fn annotations<'t>(declaration: Node<'t>) -> Vec<Node<'t>> {
    modifiers(declaration)
        .map(|holder| {
            children(holder)
                .into_iter()
                .filter(|part| matches!(part.kind(), "annotation" | "marker_annotation"))
                .collect()
        })
        .unwrap_or_default()
}

/// `Names.annotationName`: the last segment of the annotation's type.
fn annotation_name(file: &SourceFile, annotation: Node) -> String {
    let name = annotation
        .child_by_field_name("name")
        .map(|name| compact(file, name))
        .unwrap_or_default();
    name.rsplit('.').next().unwrap_or("").to_string()
}

/// `Names.hasAnnotation`.
fn has_annotation(file: &SourceFile, declaration: Node, simple: &str) -> bool {
    annotations(declaration)
        .into_iter()
        .any(|annotation| annotation_name(file, annotation) == simple)
}

/// `Lombok.annotationText`: the first annotation of that name, with the blanks taken out. javac prints it with
/// `toString`; the only questions asked of it are substring tests (`PRIVATE`, `makeFinal=true` once blanks are gone),
/// which the source text answers the same.
fn annotation_text(file: &SourceFile, declaration: Node, simple: &str) -> String {
    let found = annotations(declaration)
        .into_iter()
        .find(|annotation| annotation_name(file, *annotation) == simple);
    found
        .map(|annotation| {
            file.text_of(annotation)
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect()
        })
        .unwrap_or_default()
}

fn qualify(pkg: &str, name: &str) -> String {
    if pkg.is_empty() {
        name.to_string()
    } else {
        format!("{pkg}.{name}")
    }
}

// ---- model ----

/// `model/Unit.java`: a file's package and imports. Static imports only count for the Lombok test.
#[derive(Default)]
struct Unit {
    file: String,
    pkg: String,
    single: HashMap<String, String>,
    on_demand: Vec<String>,
    lombok: bool,
}

fn read_unit(file: &SourceFile, relative: &str) -> Unit {
    let mut unit = Unit {
        file: relative.to_string(),
        ..Unit::default()
    };
    for node in named_children(file.tree.root_node()) {
        match node.kind() {
            "package_declaration" => {
                if let Some(name) = named_children(node)
                    .into_iter()
                    .find(|part| matches!(part.kind(), "identifier" | "scoped_identifier"))
                {
                    unit.pkg = compact(file, name);
                }
            }
            "import_declaration" => {
                let parts = children(node);
                let Some(name) = parts
                    .iter()
                    .find(|part| matches!(part.kind(), "identifier" | "scoped_identifier"))
                else {
                    continue;
                };
                let base = compact(file, *name);
                let wildcard = parts.iter().any(|part| part.kind() == "asterisk");
                unit.lombok |= base.starts_with("lombok.") || (wildcard && base == "lombok");
                if parts.iter().any(|part| part.kind() == "static") {
                    continue;
                }
                if wildcard {
                    unit.on_demand.push(base);
                } else {
                    let simple = base.rsplit('.').next().unwrap_or("").to_string();
                    unit.single.insert(simple, base);
                }
            }
            _ => {}
        }
    }
    unit
}

/// `model/FieldInfo.java`: one declarator of a field, or one record component. `decl` holds the modifiers.
struct Field<'t> {
    name: String,
    decl: Node<'t>,
    value: Option<Node<'t>>,
    is_static: bool,
}

/// `model/MethodInfo.java`, as far as `Prepare` and `Surface.isMain` read it.
struct Method<'t> {
    name: String,
    ctor: bool,
    is_static: bool,
    params: usize,
    body: Option<Node<'t>>,
    accessor_field: Option<String>,
    main: bool,
}

/// `TypeInfo.readMethod`, for a method or constructor node; `Surface.isMain` decides `main`.
fn read_method<'t>(file: &SourceFile, node: Node<'t>, ctor: bool) -> Method<'t> {
    let name = if ctor {
        "<init>".to_string()
    } else {
        node.child_by_field_name("name")
            .map(|name| file.text_of(name).to_string())
            .unwrap_or_default()
    };
    let written = node.child_by_field_name("parameters").map(parts).unwrap_or_default();
    let written: Vec<Node> = written
        .into_iter()
        .filter(|param| matches!(param.kind(), "formal_parameter" | "spread_parameter"))
        .collect();
    let is_static = has_modifier(node, "static");
    let void = node
        .child_by_field_name("type")
        .is_some_and(|ty| ty.kind() == "void_type");
    let main = !ctor
        && name == "main"
        && is_static
        && has_modifier(node, "public")
        && void
        && launch::launchable(file, &written);
    Method {
        name,
        ctor,
        is_static,
        params: written.len(),
        body: node.child_by_field_name("body"),
        accessor_field: None,
        main,
    }
}

/// `model/TypeInfo.java`.
struct TypeInfo<'t> {
    unit: usize,
    node: Node<'t>,
    kind: Kind,
    outer: Option<usize>,
    simple: String,
    qualified: String,
    fqn: String,
    id: String,
    type_vars: HashSet<String>,
    nested: HashMap<String, usize>,
    fields: Vec<Field<'t>>,
    cases: Vec<String>,
    methods: Vec<Method<'t>>,
    supers: Vec<usize>,
    linked: bool,
    design_kind: &'static str,
    lombok_private: bool,
    lombok_final: bool,
    lombok_replaceable: bool,
}

impl TypeInfo<'_> {
    fn is_interface(&self) -> bool {
        matches!(self.kind, Kind::Interface | Kind::Annotation)
    }

    /// `FieldInfo.isPrivate`.
    fn is_private(&self, field: &Field) -> bool {
        has_modifier(field.decl, "private")
            || has_modifier(field.decl, "protected")
            || self.kind == Kind::Record
            || self.lombok_private
    }

    /// `FieldInfo.isFinal`.
    fn is_final(&self, field: &Field) -> bool {
        has_modifier(field.decl, "final") || self.kind == Kind::Record || self.lombok_final
    }
}

/// The type trees of the `extends` and `implements` clauses in javac's order: a class's superclass first. An
/// interface's `extends` list is its `implements` list in javac's tree.
fn super_trees<'t>(node: Node<'t>, kind: Kind) -> Vec<Node<'t>> {
    let mut found = Vec::new();
    if kind == Kind::Class {
        if let Some(superclass) = node.child_by_field_name("superclass") {
            found.extend(parts(superclass));
        }
    }
    let list = match kind {
        Kind::Interface => children(node)
            .into_iter()
            .find(|part| part.kind() == "extends_interfaces"),
        Kind::Annotation => None,
        _ => node.child_by_field_name("interfaces"),
    };
    if let Some(list) = list {
        for lists in parts(list) {
            found.extend(parts(lists));
        }
    }
    found
}

/// Where a name is looked up: the type it is written in (`Site.owner`) and that type's file.
#[derive(Clone, Copy)]
struct Site {
    owner: Option<usize>,
    unit: usize,
}

/// `resolve/Project.java`, with `Prepare`, `Mutability` and `TypeFacts` on top of it.
struct Project<'t> {
    sources: &'t [SourceFile],
    units: Vec<Unit>,
    types: Vec<TypeInfo<'t>>,
    by_fqn: HashMap<String, Vec<usize>>,
}

impl<'t> Project<'t> {
    /// `Project.registerUnit`: the top-level types of a file, each followed by its member types.
    fn register_unit(&mut self, unit: usize) {
        let sources: &'t [SourceFile] = self.sources;
        for node in parts(sources[unit].tree.root_node()) {
            if type_kind(node.kind()).is_some() {
                self.register(unit, node, None);
            }
        }
    }

    /// `Project.register`.
    fn register(&mut self, unit: usize, node: Node<'t>, outer: Option<usize>) {
        let info = self.read_type(unit, node, outer);
        let index = self.types.len();
        let (fqn, simple) = (info.fqn.clone(), info.simple.clone());
        self.types.push(info);
        self.by_fqn.entry(fqn).or_default().push(index);
        if let Some(outer) = outer {
            self.types[outer].nested.insert(simple, index);
        }
        let members = node.child_by_field_name("body").map(body_members).unwrap_or_default();
        for member in members {
            if type_kind(member.kind()).is_some() {
                self.register(unit, member, Some(index));
            }
        }
    }

    /// The `TypeInfo` constructor and `readMembers`: fields and constants in source order (a record's components
    /// first, as javac puts them), then methods. An enum constant is a case.
    fn read_type(&self, unit: usize, node: Node<'t>, outer: Option<usize>) -> TypeInfo<'t> {
        let sources: &'t [SourceFile] = self.sources;
        let file = &sources[unit];
        let kind = type_kind(node.kind()).expect("a type declaration");
        let simple = node
            .child_by_field_name("name")
            .map(|name| file.text_of(name).to_string())
            .unwrap_or_default();
        let (qualified, fqn) = match outer {
            None => (simple.clone(), qualify(&self.units[unit].pkg, &simple)),
            Some(outer) => (
                format!("{}.{simple}", self.types[outer].qualified),
                format!("{}.{simple}", self.types[outer].fqn),
            ),
        };
        let id = format!("{}#{qualified}", self.units[unit].file);
        let mut type_vars = HashSet::new();
        if let Some(list) = node.child_by_field_name("type_parameters") {
            for parameter in parts(list) {
                if let Some(name) = children(parameter)
                    .into_iter()
                    .find(|part| part.kind() == "type_identifier")
                {
                    type_vars.insert(file.text_of(name).to_string());
                }
            }
        }
        let is_interface = matches!(kind, Kind::Interface | Kind::Annotation);
        let mut fields = Vec::new();
        let mut cases = Vec::new();
        let mut methods = Vec::new();
        if kind == Kind::Record {
            for component in node.child_by_field_name("parameters").map(parts).unwrap_or_default() {
                if let Some(name) = component_name(component) {
                    fields.push(Field {
                        name: file.text_of(name).to_string(),
                        decl: component,
                        value: None,
                        is_static: false,
                    });
                }
            }
        }
        let members = node.child_by_field_name("body").map(body_members).unwrap_or_default();
        for member in &members {
            match member.kind() {
                "enum_constant" => {
                    if let Some(name) = member.child_by_field_name("name") {
                        cases.push(file.text_of(name).to_string());
                    }
                }
                "field_declaration" | "constant_declaration" => {
                    let is_static = is_interface || has_modifier(*member, "static");
                    for declarator in children(*member)
                        .into_iter()
                        .filter(|part| part.kind() == "variable_declarator")
                    {
                        if let Some(name) = declarator.child_by_field_name("name") {
                            fields.push(Field {
                                name: file.text_of(name).to_string(),
                                decl: *member,
                                value: declarator.child_by_field_name("value"),
                                is_static,
                            });
                        }
                    }
                }
                _ => {}
            }
        }
        for member in &members {
            match member.kind() {
                "method_declaration" => methods.push(read_method(file, *member, false)),
                "constructor_declaration" | "compact_constructor_declaration" => {
                    methods.push(read_method(file, *member, true))
                }
                _ => {}
            }
        }
        TypeInfo {
            unit,
            node,
            kind,
            outer,
            simple,
            qualified,
            fqn,
            id,
            type_vars,
            nested: HashMap::new(),
            fields,
            cases,
            methods,
            supers: Vec::new(),
            linked: false,
            design_kind: "",
            lombok_private: false,
            lombok_final: false,
            lombok_replaceable: false,
        }
    }

    // ---- name resolution: resolve/Project.java ----

    /// `Project.find`: the one project type of that name.
    fn find(&self, fqn: &str) -> Option<usize> {
        match self.by_fqn.get(fqn) {
            Some(found) if found.len() == 1 => Some(found[0]),
            _ => None,
        }
    }

    fn known(&self, fqn: &str) -> bool {
        self.by_fqn.contains_key(fqn)
    }

    /// `Project.link`: resolves the `extends` and `implements` of a type once.
    fn link(&mut self, index: usize) {
        if self.types[index].linked {
            return;
        }
        self.types[index].linked = true;
        let (node, unit, outer, kind) = {
            let info = &self.types[index];
            (info.node, info.unit, info.outer, info.kind)
        };
        let site = Site { owner: outer, unit };
        for tree in super_trees(node, kind) {
            if let Some(resolved) = self.resolve_tree(tree, site) {
                self.types[index].supers.push(resolved);
            }
        }
    }

    /// `Project.memberType`: a member type of the type or of one of its supertypes, nearest first.
    fn member_type(&mut self, index: usize, name: &str) -> Option<usize> {
        let mut queue = VecDeque::from([index]);
        let mut seen = HashSet::new();
        while let Some(current) = queue.pop_front() {
            if !seen.insert(current) {
                continue;
            }
            if let Some(member) = self.types[current].nested.get(name) {
                return Some(*member);
            }
            self.link(current);
            queue.extend(self.types[current].supers.iter().copied());
        }
        None
    }

    /// `Project.resolveSimple`: the enclosing types and their members, then the imports of the file.
    fn resolve_simple(&mut self, name: &str, site: Site) -> Option<usize> {
        let mut current = site.owner;
        while let Some(index) = current {
            if self.types[index].type_vars.contains(name) {
                return None;
            }
            let member = if self.types[index].simple == name {
                Some(index)
            } else {
                self.member_type(index, name)
            };
            if member.is_some() {
                return member;
            }
            current = self.types[index].outer;
        }
        self.imported(name, site.unit)
    }

    /// `Project.imported`: a single import, the package, then the one on-demand import that has the name.
    fn imported(&self, name: &str, unit: usize) -> Option<usize> {
        let unit = &self.units[unit];
        if let Some(single) = unit.single.get(name) {
            return self.find(single);
        }
        let same_package = qualify(&unit.pkg, name);
        if self.known(&same_package) {
            return self.find(&same_package);
        }
        let mut candidates: Vec<usize> = Vec::new();
        for base in &unit.on_demand {
            if let Some(found) = self.find(&format!("{base}.{name}")) {
                if !candidates.contains(&found) {
                    candidates.push(found);
                }
            }
        }
        if candidates.len() == 1 {
            Some(candidates[0])
        } else {
            None
        }
    }

    /// `Project.resolveQualified`.
    fn resolve_qualified(&mut self, names: &[String], site: Site) -> Option<usize> {
        if names.is_empty() {
            return None;
        }
        if let Some(first) = self.resolve_simple(&names[0], site) {
            return self.walk(first, &names[1..]);
        }
        for end in 2..=names.len() {
            let fqn = names[..end].join(".");
            if self.known(&fqn) {
                return match self.find(&fqn) {
                    Some(found) => self.walk(found, &names[end..]),
                    None => None,
                };
            }
        }
        None
    }

    /// `Project.walk`.
    fn walk(&mut self, start: usize, rest: &[String]) -> Option<usize> {
        let mut current = Some(start);
        for part in rest {
            current = match current {
                Some(index) => self.member_type(index, part),
                None => None,
            };
        }
        current
    }

    /// `Project.resolveTree`: the project type a written type names. A generic type is its raw type; an array, a
    /// primitive or a wildcard names none.
    fn resolve_tree(&mut self, node: Node<'t>, site: Site) -> Option<usize> {
        let sources: &'t [SourceFile] = self.sources;
        let file = &sources[site.unit];
        match node.kind() {
            "type_identifier" | "identifier" => self.resolve_simple(file.text_of(node), site),
            "scoped_type_identifier" | "scoped_identifier" => {
                let names = segments(file, node)?;
                self.resolve_qualified(&names, site)
            }
            "generic_type" | "annotated_type" => {
                let raw = raw_type(node);
                if raw.id() == node.id() {
                    None
                } else {
                    self.resolve_tree(raw, site)
                }
            }
            _ => None,
        }
    }

    // ---- facts/Lombok.java and facts/Prepare.java ----

    /// `Lombok.apply`, as far as types read it: the class-level switches. A file without a Lombok import is left as
    /// it is.
    fn apply_lombok(&mut self, index: usize) {
        let sources: &'t [SourceFile] = self.sources;
        let (unit, node) = (self.types[index].unit, self.types[index].node);
        if !self.units[unit].lombok {
            return;
        }
        let file = &sources[unit];
        let value = has_annotation(file, node, "Value");
        let defaults = annotation_text(file, node, "FieldDefaults");
        let replaceable = !value && REPLACING.iter().any(|name| has_annotation(file, node, name));
        let info = &mut self.types[index];
        info.lombok_private = value || defaults.contains("PRIVATE");
        info.lombok_final = value || defaults.contains("makeFinal=true");
        info.lombok_replaceable = replaceable;
    }

    /// `Prepare.markAccessors`: a method that only returns a non-static field is that field's accessor.
    fn mark_accessors(&mut self, index: usize) {
        let sources: &'t [SourceFile] = self.sources;
        let file = &sources[self.types[index].unit];
        let found: Vec<(usize, String)> = {
            let info = &self.types[index];
            info.methods
                .iter()
                .enumerate()
                .filter_map(|(at, method)| {
                    if method.ctor || method.is_static || method.params != 0 {
                        return None;
                    }
                    let returned = returned_name(file, method.body?)?;
                    let field = info.fields.iter().find(|field| field.name == returned)?;
                    if field.is_static { None } else { Some((at, returned)) }
                })
                .collect()
        };
        for (at, name) in found {
            self.types[index].methods[at].accessor_field = Some(name);
        }
    }

    /// `Prepare.kindOf`.
    fn design_kind(&self, index: usize) -> &'static str {
        let info = &self.types[index];
        match info.kind {
            Kind::Interface | Kind::Annotation => "interface",
            Kind::Enum => "enum",
            Kind::Record => "data",
            Kind::Class => {
                if info.methods.iter().any(|method| !method.ctor && !trivial(method)) {
                    "class"
                } else {
                    "data"
                }
            }
        }
    }

    // ---- facts/Mutability.java ----

    /// `Mutability.isMutable`: a private or final field that is only ever given fresh collections or arrays.
    fn is_mutable(&mut self, type_index: usize, field_index: usize) -> bool {
        let sources: &'t [SourceFile] = self.sources;
        let (unit, owner, name, decl, value, private, is_final, replaceable) = {
            let info = &self.types[type_index];
            let field = &info.fields[field_index];
            (
                info.unit,
                info.node,
                field.name.clone(),
                field.decl,
                field.value,
                info.is_private(field),
                info.is_final(field),
                info.lombok_replaceable,
            )
        };
        let file = &sources[unit];
        let settable = replaceable || has_annotation(file, decl, "Setter") || has_annotation(file, decl, "With");
        if !(private || is_final) || (!is_final && settable) {
            return false;
        }
        let mut assigned: Vec<Node<'t>> = value.into_iter().collect();
        let mut top = type_index;
        while let Some(outer) = self.types[top].outer {
            top = outer;
        }
        let top_node = self.types[top].node;
        let mut scan = Assignments {
            file,
            name: &name,
            owner: owner.id(),
            assigned: &mut assigned,
            classes: Vec::new(),
            shadowed: vec![false],
        };
        scan.scan(top_node, false);
        !assigned.is_empty() && assigned.iter().all(|value| self.fresh(*value, type_index))
    }

    /// `Mutability.fresh`: an array, or `new T(...)` of a collection or buffer class from outside the project.
    fn fresh(&mut self, value: Node<'t>, type_index: usize) -> bool {
        let sources: &'t [SourceFile] = self.sources;
        let expression = unparenthesized(value);
        match expression.kind() {
            "array_creation_expression" | "array_initializer" | "element_value_array_initializer" => true,
            "object_creation_expression" => {
                if children(expression).iter().any(|part| part.kind() == "class_body") {
                    return false;
                }
                let Some(created) = expression.child_by_field_name("type") else {
                    return false;
                };
                let unit = self.types[type_index].unit;
                let site = Site {
                    owner: Some(type_index),
                    unit,
                };
                let resolved = self.resolve_tree(created, site);
                let last = segments(&sources[unit], raw_type(created)).and_then(|names| names.last().cloned());
                resolved.is_none() && last.is_some_and(|simple| CREATED.contains(&simple.as_str()))
            }
            _ => false,
        }
    }

    // ---- facts/TypeFacts.java ----

    /// `TypeInfo.exported`: public, and for a member type inside a type that is exported itself.
    fn exported(&self, index: usize) -> bool {
        let info = &self.types[index];
        let visible = has_modifier(info.node, "public");
        match info.outer {
            None => visible,
            Some(outer) => self.exported(outer) && (visible || self.types[outer].is_interface()),
        }
    }

    /// `TypeFacts.fields`.
    fn field_facts(&mut self, index: usize) -> Vec<Value> {
        let mut facts = Vec::new();
        for at in 0..self.types[index].fields.len() {
            if self.types[index].fields[at].is_static {
                continue;
            }
            let mutable = self.is_mutable(index, at);
            let info = &self.types[index];
            let field = &info.fields[at];
            let mut entry = Map::new();
            entry.insert("name".to_string(), json!(field.name));
            if mutable {
                entry.insert("mutable".to_string(), json!(true));
            }
            if info.is_private(field) {
                entry.insert("private".to_string(), json!(true));
            }
            facts.push(Value::Object(entry));
        }
        facts
    }

    /// `TypeFacts.build`. Every type has a design kind, so `supertypes` keeps every linked supertype.
    fn type_facts(&mut self, index: usize) -> Value {
        let exported = self.exported(index);
        let fields = self.field_facts(index);
        self.link(index);
        let mut supertypes: Vec<&str> = Vec::new();
        for parent in &self.types[index].supers {
            let id = self.types[*parent].id.as_str();
            if !supertypes.contains(&id) {
                supertypes.push(id);
            }
        }
        let info = &self.types[index];
        let mut facts = Map::new();
        facts.insert("id".to_string(), json!(info.id));
        facts.insert("file".to_string(), json!(self.units[info.unit].file));
        facts.insert("name".to_string(), json!(info.simple));
        facts.insert("line".to_string(), json!(info.node.start_position().row + 1));
        facts.insert("kind".to_string(), json!(info.design_kind));
        facts.insert("exported".to_string(), json!(exported));
        facts.insert("fields".to_string(), Value::Array(fields));
        if !supertypes.is_empty() {
            facts.insert("supertypes".to_string(), json!(supertypes));
        }
        if info.kind == Kind::Enum {
            facts.insert("cases".to_string(), json!(info.cases));
        }
        Value::Object(facts)
    }

    /// `DesignFacts.facts` without the callables: `Prepare.run`, then the types in registration order and one module
    /// per file, marked `entry` when a type in it declares `main`.
    fn facts(&mut self) -> (Vec<Value>, Vec<Value>) {
        for index in 0..self.types.len() {
            self.apply_lombok(index);
        }
        for index in 0..self.types.len() {
            self.mark_accessors(index);
        }
        for index in 0..self.types.len() {
            let kind = self.design_kind(index);
            self.types[index].design_kind = kind;
        }
        let mut starters: HashSet<usize> = HashSet::new();
        for info in &self.types {
            if info.methods.iter().any(|method| method.main) {
                starters.insert(info.unit);
            }
        }
        let mut types = Vec::new();
        for index in 0..self.types.len() {
            types.push(self.type_facts(index));
        }
        let mut modules = Vec::new();
        for (at, unit) in self.units.iter().enumerate() {
            let mut module = Map::new();
            module.insert("file".to_string(), json!(unit.file));
            module.insert("role".to_string(), json!("production"));
            if starters.contains(&at) {
                module.insert("entry".to_string(), json!(true));
            }
            modules.push(Value::Object(module));
        }
        (modules, types)
    }
}

/// `Prepare.returnedName`: the field a method body returns, as `x` or `this.x`, when that is all it does.
fn returned_name(file: &SourceFile, body: Node) -> Option<String> {
    let all = statements(body);
    if all.len() != 1 || all[0].kind() != "return_statement" {
        return None;
    }
    let expression = unparenthesized(parts(all[0]).into_iter().next()?);
    match expression.kind() {
        "identifier" => Some(file.text_of(expression).to_string()),
        "field_access" => {
            let object = unparenthesized(expression.child_by_field_name("object")?);
            if object.kind() != "this" {
                return None;
            }
            Some(file.text_of(expression.child_by_field_name("field")?).to_string())
        }
        _ => None,
    }
}

/// `Prepare.trivial`: an accessor, or `toString`, `hashCode`, `equals` or a setter that does not make a class behave.
fn trivial(method: &Method) -> bool {
    if method.accessor_field.is_some() {
        return true;
    }
    !method.is_static
        && ((method.name == "toString" && method.params == 0)
            || (method.name == "hashCode" && method.params == 0)
            || (method.name == "equals" && method.params == 1)
            || is_setter(method))
}

/// `Prepare.isSetter`: `setX(v)` whose body is one plain assignment.
fn is_setter(method: &Method) -> bool {
    if !method.name.starts_with("set") || method.params != 1 {
        return false;
    }
    let Some(body) = method.body else { return false };
    let all = statements(body);
    if all.len() != 1 || all[0].kind() != "expression_statement" {
        return false;
    }
    let Some(assignment) = parts(all[0]).into_iter().next() else {
        return false;
    };
    assignment.kind() == "assignment_expression"
        && assignment
            .child_by_field_name("operator")
            .is_some_and(|operator| operator.kind() == "=")
}

// ---- the assignments of a field: facts/Mutability.java, Assignments ----

/// Whether a type declaration, or an anonymous class body, declares a field, constant or record component `name`
/// of its own: `Assignments.declaresField`.
fn declares_field(file: &SourceFile, class: Node, name: &str) -> bool {
    let named = |node: Option<Node>| node.is_some_and(|node| file.text_of(node) == name);
    let body = if class.kind() == "class_body" {
        Some(class)
    } else {
        class.child_by_field_name("body")
    };
    if class.kind() == "record_declaration" {
        let components = class.child_by_field_name("parameters").map(parts).unwrap_or_default();
        if components.into_iter().any(|component| named(component_name(component))) {
            return true;
        }
    }
    let Some(body) = body else { return false };
    for member in body_members(body) {
        let found = match member.kind() {
            "enum_constant" => named(member.child_by_field_name("name")),
            "field_declaration" | "constant_declaration" => children(member)
                .into_iter()
                .any(|part| part.kind() == "variable_declarator" && named(part.child_by_field_name("name"))),
            _ => false,
        };
        if found {
            return true;
        }
    }
    false
}

/// Whether a node introduces a variable called `name`: a local, parameter, catch or resource variable, a lambda
/// parameter or a pattern binding.
fn binds(file: &SourceFile, node: Node, name: &str) -> bool {
    let named = |node: Option<Node>| node.is_some_and(|node| file.text_of(node) == name);
    match node.kind() {
        "variable_declarator"
        | "formal_parameter"
        | "catch_formal_parameter"
        | "enhanced_for_statement"
        | "resource"
        | "instanceof_expression" => named(node.child_by_field_name("name")),
        "lambda_expression" => match node.child_by_field_name("parameters") {
            Some(single) if single.kind() == "identifier" => file.text_of(single) == name,
            Some(listed) if listed.kind() == "inferred_parameters" => parts(listed)
                .into_iter()
                .any(|parameter| parameter.kind() == "identifier" && file.text_of(parameter) == name),
            _ => false,
        },
        "type_pattern" | "record_pattern_component" => parts(node)
            .last()
            .is_some_and(|last| last.kind() == "identifier" && file.text_of(*last) == name),
        _ => false,
    }
}

/// `Assignments.declaresLocal`: a variable `name` anywhere in a method, not looking into the classes inside it.
fn declares_local(file: &SourceFile, node: Node, name: &str, anonymous: bool) -> bool {
    let kind = node.kind();
    if type_kind(kind).is_some() || (kind == "class_body" && anonymous) {
        return false;
    }
    if binds(file, node, name) {
        return true;
    }
    let creation = matches!(kind, "object_creation_expression" | "enum_constant");
    children(node)
        .into_iter()
        .any(|child| declares_local(file, child, name, creation && child.kind() == "class_body"))
}

/// `Mutability.Assignments`: the values given to the field `name` of the type `owner` anywhere in the outermost type
/// that holds it. A nested class that declares a field of that name, and a method that declares a variable of it,
/// hide it; `this.x` counts only directly inside `owner`. A compound assignment is collected as the assignment
/// itself, which is never a fresh value.
struct Assignments<'a, 't> {
    file: &'a SourceFile,
    name: &'a str,
    owner: usize,
    assigned: &'a mut Vec<Node<'t>>,
    classes: Vec<usize>,
    shadowed: Vec<bool>,
}

impl<'t> Assignments<'_, 't> {
    fn hidden(&self) -> bool {
        self.shadowed.last().copied().unwrap_or(false)
    }

    fn scan(&mut self, node: Node<'t>, anonymous: bool) {
        let kind = node.kind();
        if type_kind(kind).is_some() || (kind == "class_body" && anonymous) {
            let is_owner = node.id() == self.owner;
            let hides = !is_owner && declares_field(self.file, node, self.name);
            let hidden = !is_owner && (hides || self.hidden());
            self.classes.push(node.id());
            self.shadowed.push(hidden);
            self.descend(node);
            self.shadowed.pop();
            self.classes.pop();
            return;
        }
        if matches!(
            kind,
            "method_declaration" | "constructor_declaration" | "compact_constructor_declaration"
        ) {
            let hidden = self.hidden() || declares_local(self.file, node, self.name, false);
            self.shadowed.push(hidden);
            self.descend(node);
            self.shadowed.pop();
            return;
        }
        match kind {
            "assignment_expression" => self.assignment(node),
            "element_value_pair" => {
                let key = node.child_by_field_name("key");
                if key.is_some_and(|key| self.file.text_of(key) == self.name) && !self.hidden() {
                    if let Some(value) = node.child_by_field_name("value") {
                        self.assigned.push(value);
                    }
                }
            }
            _ => {}
        }
        self.descend(node);
    }

    fn descend(&mut self, node: Node<'t>) {
        let creation = matches!(node.kind(), "object_creation_expression" | "enum_constant");
        for child in children(node) {
            self.scan(child, creation && child.kind() == "class_body");
        }
    }

    fn assignment(&mut self, node: Node<'t>) {
        let Some(left) = node.child_by_field_name("left") else {
            return;
        };
        if !self.names(left) {
            return;
        }
        let compound = node
            .child_by_field_name("operator")
            .is_some_and(|operator| operator.kind() != "=");
        if compound {
            self.assigned.push(node);
        } else if let Some(right) = node.child_by_field_name("right") {
            self.assigned.push(right);
        }
    }

    /// `Assignments.names`: whether the assigned variable is the field.
    fn names(&self, variable: Node) -> bool {
        let variable = unparenthesized(variable);
        match variable.kind() {
            "identifier" => self.file.text_of(variable) == self.name && !self.hidden(),
            "field_access" => {
                let field = variable.child_by_field_name("field");
                let object = variable.child_by_field_name("object").map(unparenthesized);
                field.is_some_and(|field| field.kind() == "identifier" && self.file.text_of(field) == self.name)
                    && object.is_some_and(|object| object.kind() == "this")
                    && self.classes.last() == Some(&self.owner)
            }
            _ => false,
        }
    }
}
