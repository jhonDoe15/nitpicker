//! `java-structure --structure <out> --classes <out> --project <dir> <root>...`: the structure metrics of
//! `languages/java/gradle/StructureMetrics.java` (one entry per method, constructor, initializer block, field
//! initializer and lambda, and the classes of each file) from the tree-sitter tree, without a JVM. The two files
//! hold what that program writes, after the header every engine output starts with: the structure file's entries as
//! `functions`, the classes file's `files` and `classes`. `parity/java-structure/` regenerates the expected answers
//! from it. Exit status 3
//! (reason on stderr) means "leave this module to StructureMetrics": a file the grammar rejects, a symbolic link,
//! or a type spelling the printer does not cover.
use crate::engine::source::Up;
use crate::engine::report;
use crate::engine::Language;
use crate::engine::source::{SourceFile, children, named_children};
use crate::java::Java;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tree_sitter::Node;

const LEAVE_TO_JVM: i32 = 3;
const MAX_REPORTED_ERRORS: usize = 5;

fn leave(reason: &str) -> ! {
    crate::engine::stop::stop(LEAVE_TO_JVM, &format!("nitpicker-engine java-structure: {reason}"))
}

/// One `java-structure` call: the files it describes, by path and by the name it reports, and where it writes.
pub struct Call {
    pub files: Vec<(PathBuf, String)>,
    structure: String,
    classes: String,
}

/// What one file adds to the two files, or the error line it gives.
pub type Described = Result<(Vec<Value>, Value, Vec<Value>), String>;

pub fn run(args: &[String]) {
    let call = prepare(args);
    let described = call.files.iter().map(|(path, relative)| read(path, relative)).collect();
    call.write(described);
}

/// Reads the arguments and lists the files; stops the run as the command does when a file is outside the project.
pub fn prepare(args: &[String]) -> Call {
    let mut arguments = crate::cli::Args::new("java-structure", args);
    let (mut structure, mut classes, mut project) = (None, None, None);
    let mut roots = Vec::new();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--structure" => structure = Some(arguments.value("--structure")),
            "--classes" => classes = Some(arguments.value("--classes")),
            "--project" => project = Some(arguments.value("--project")),
            _ => roots.push(arguments.positional(argument)),
        }
    }
    let structure = arguments.required(structure, "--structure");
    let classes = arguments.required(classes, "--classes");
    let project = arguments.required(project, "--project");
    let project = std::path::absolute(&project).unwrap_or_else(|problem| leave(&format!("cannot resolve {project}: {problem}")));
    let files = java_files(&project, &roots)
        .into_iter()
        .map(|path| match path.strip_prefix(&project) {
            Ok(relative) => {
                let relative = relative.to_string_lossy().replace('\\', "/");
                (path, relative)
            }
            Err(_) => leave(&format!("{} is outside the project", path.display())),
        })
        .collect();
    Call { files, structure, classes }
}

/// Parses one file on its own and describes it.
pub fn read(path: &PathBuf, relative: &str) -> Described {
    match crate::engine::runner::parse(path, &Java) {
        Some(file) => describe(&file, relative),
        None => Err(format!("{relative}: cannot read or parse")),
    }
}

/// Describes a file parsed as `runner::parse` parses it.
pub fn describe(file: &SourceFile, relative: &str) -> Described {
    if Java.broken(file) {
        return Err(format!("{relative}: syntax error"));
    }
    if !crate::engine::guard::within_limit(&file.tree) {
        return Err(format!("{relative}: {}", crate::engine::guard::TOO_DEEP));
    }
    let (mut entries, mut class_entries) = (Vec::new(), Vec::new());
    let described = crate::engine::guard::file("java-structure", relative, || {
        let mut collector = Collector { file, name: relative, entries: &mut entries, scopes: Vec::new() };
        let root = file.tree.root_node();
        for member in named_children(root) {
            collector.visit_type(member, "");
        }
        let entry = describe_file(file, root);
        let mut found = ClassCollector { file, name: relative, classes: &mut class_entries };
        found.scan(root, "");
        entry
    });
    match described {
        Ok(entry) => Ok((entries, entry, class_entries)),
        Err(reason) => Err(format!("{relative}: {reason}")),
    }
}

impl Call {
    /// Writes the two files from what each file of `files` gave, in order, or stops as the command does.
    pub fn write(&self, described: Vec<Described>) {
        let (mut entries, mut file_entries, mut class_entries, mut errors) = (Vec::new(), Map::new(), Vec::new(), Vec::new());
        for ((_, relative), found) in self.files.iter().zip(described) {
            match found {
                Ok((functions, entry, classes)) => {
                    entries.extend(functions);
                    file_entries.insert(relative.clone(), entry);
                    class_entries.extend(classes);
                }
                Err(error) => errors.push(error),
            }
        }
        if !errors.is_empty() {
            let shown: Vec<&str> = errors.iter().take(MAX_REPORTED_ERRORS).map(String::as_str).collect();
            leave(&format!("could not parse the sources:\n{}", shown.join("\n")));
        }
        write(&self.structure, &report::facts("java-structure", Vec::new(), json!({ "functions": entries })));
        write(&self.classes, &report::facts("java-structure", Vec::new(), json!({ "files": file_entries, "classes": class_entries })));
    }
}

fn write(path: &str, value: &Value) {
    let text = format!("{}\n", serde_json::to_string(value).expect("json"));
    std::fs::write(path, text).unwrap_or_else(|problem| leave(&format!("cannot write {path}: {problem}")));
}

/// Each root's `*.java` files, sorted by path bytes as `java.nio.file.Path` orders them, root after root.
fn java_files(project: &Path, roots: &[String]) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for root in roots {
        let root = project.join(root);
        if !root.exists() {
            continue;
        }
        let mut found = Vec::new();
        for entry in walkdir::WalkDir::new(&root).follow_links(false) {
            let entry = entry.unwrap_or_else(|problem| leave(&format!("cannot walk {}: {problem}", root.display())));
            if entry.path_is_symlink() {
                leave(&format!("symbolic link {}", entry.path().display()));
            }
            if entry.file_type().is_file() && entry.path().as_os_str().as_encoded_bytes().ends_with(b".java") {
                found.push(entry.into_path());
            }
        }
        found.sort_by(|a, b| a.as_os_str().as_encoded_bytes().cmp(b.as_os_str().as_encoded_bytes()));
        files.extend(found);
    }
    files
}

fn is_comment(node: Node) -> bool {
    matches!(node.kind(), "line_comment" | "block_comment")
}

fn is_class_like(node: Node) -> bool {
    matches!(
        node.kind(),
        "class_declaration" | "interface_declaration" | "enum_declaration" | "record_declaration" | "annotation_type_declaration"
    )
}

/// The text of a name made of tokens (`a.b.C`), without the blanks and comments between them.
pub(super) fn compact(file: &SourceFile, node: Node) -> String {
    if node.child_count() == 0 {
        return file.text_of(node).to_string();
    }
    children(node).into_iter().filter(|child| !is_comment(*child)).map(|child| compact(file, child)).collect()
}

fn line_of(node: Node) -> u64 {
    node.start_position().row as u64 + 1
}

/// The line of the last character of the node, as `getEndPosition - 1` gives it.
fn end_line_of(node: Node) -> u64 {
    let end = node.end_position();
    if end.column == 0 && end.row > node.start_position().row { end.row as u64 } else { end.row as u64 + 1 }
}

fn describe_file(file: &SourceFile, root: Node) -> Value {
    let mut package = String::new();
    let mut imports = Vec::new();
    for node in named_children(root) {
        match node.kind() {
            "package_declaration" => {
                if let Some(name) = named_children(node).into_iter().find(|n| matches!(n.kind(), "identifier" | "scoped_identifier")) {
                    package = compact(file, name);
                }
            }
            "import_declaration" => {
                let parts = children(node);
                if parts.iter().any(|part| part.kind() == "static") {
                    continue;
                }
                let name = parts.iter().find(|n| matches!(n.kind(), "identifier" | "scoped_identifier"));
                if let Some(name) = name {
                    let star = parts.iter().any(|part| part.kind() == "asterisk");
                    imports.push(format!("{}{}", compact(file, *name), if star { ".*" } else { "" }));
                }
            }
            _ => {}
        }
    }
    json!({ "package": package, "imports": imports })
}

// ---- type spelling ----

/// A type variable in scope: its name and the first bound, if any.
type Variables<'t> = HashMap<String, Option<Node<'t>>>;

fn array_dimensions(node: Option<Node>) -> usize {
    node.map_or(0, |dims| {
        if children(dims).iter().any(|part| matches!(part.kind(), "annotation" | "marker_annotation")) {
            leave("an annotated array dimension");
        }
        children(dims).iter().filter(|part| part.kind() == "[").count()
    })
}

fn named_parts<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    named_children(node).into_iter().filter(|child| !is_comment(*child)).collect()
}

/// javac's `toString` of a type tree.
fn print_type(file: &SourceFile, node: Node) -> String {
    match node.kind() {
        "scoped_type_identifier" | "scoped_identifier" => {
            let parts = named_parts(node);
            if parts.iter().any(|part| matches!(part.kind(), "annotation" | "marker_annotation")) {
                leave("an annotated qualified type");
            }
            parts.into_iter().map(|part| print_type(file, part)).collect::<Vec<_>>().join(".")
        }
        "generic_type" => {
            let parts = named_parts(node);
            let arguments = parts.iter().skip(1).flat_map(|list| named_parts(*list)).map(|argument| print_type(file, argument));
            format!("{}<{}>", print_type(file, parts[0]), arguments.collect::<Vec<_>>().join(", "))
        }
        "array_type" => {
            let element = node.child_by_field_name("element").expect("element");
            format!("{}{}", print_type(file, element), "[]".repeat(array_dimensions(node.child_by_field_name("dimensions"))))
        }
        "annotated_type" => {
            let parts = named_parts(node);
            let (annotations, types) = parts.split_at(parts.len() - 1);
            let mut text = String::new();
            for annotation in annotations {
                if annotation.kind() != "marker_annotation" {
                    leave("an annotation with arguments inside a type");
                }
                text.push_str(&compact(file, *annotation));
                text.push(' ');
            }
            text + &print_type(file, types[0])
        }
        "wildcard" => {
            let parts = children(node);
            if parts.iter().any(|part| matches!(part.kind(), "annotation" | "marker_annotation")) {
                leave("an annotated wildcard");
            }
            let bound = parts.iter().find(|part| part.is_named() && !is_comment(**part));
            let kind = parts.iter().find(|part| matches!(part.kind(), "extends" | "super")).map(|part| part.kind());
            match (kind, bound) {
                (Some(kind), Some(bound)) => format!("? {kind} {}", print_type(file, *bound)),
                _ => "?".to_string(),
            }
        }
        _ => compact(file, node),
    }
}

/// `erasedName`: the type without arguments; a type variable becomes its first bound, or `Object`.
fn erased_name(file: &SourceFile, node: Node, variables: &Variables) -> String {
    match node.kind() {
        "generic_type" => erased_name(file, named_parts(node)[0], variables),
        "array_type" => {
            let element = node.child_by_field_name("element").expect("element");
            format!("{}{}", erased_name(file, element, variables), "[]".repeat(array_dimensions(node.child_by_field_name("dimensions"))))
        }
        "annotated_type" => erased_name(file, *named_parts(node).last().expect("type"), variables),
        "scoped_type_identifier" => file.text_of(*named_parts(node).last().expect("name")).to_string(),
        "type_identifier" => {
            let name = file.text_of(node);
            match variables.get(name) {
                Some(bound) => {
                    let mut outer = variables.clone();
                    outer.remove(name);
                    bound.map_or_else(|| "Object".to_string(), |bound| erased_name(file, bound, &outer))
                }
                None => name.to_string(),
            }
        }
        _ => print_type(file, node),
    }
}

/// The variables a `type_parameters` node declares.
fn declared<'t>(file: &SourceFile, parameters: Option<Node<'t>>) -> Vec<(String, Option<Node<'t>>)> {
    let Some(parameters) = parameters else { return Vec::new() };
    named_parts(parameters)
        .into_iter()
        .filter(|parameter| parameter.kind() == "type_parameter")
        .filter_map(|parameter| {
            let parts = named_parts(parameter);
            let name = parts.iter().find(|part| part.kind() == "type_identifier")?;
            let bound = parts
                .iter()
                .find(|part| part.kind() == "type_bound")
                .and_then(|bound| named_parts(*bound).into_iter().next());
            Some((file.text_of(*name).to_string(), bound))
        })
        .collect()
}

// ---- the metrics of one body ----

#[derive(Default)]
struct Body {
    statements: u64,
    max_nesting: u64,
}

fn is_statement_switch(node: Node) -> bool {
    node.up().is_some_and(|parent| {
        matches!(
            parent.kind(),
            "block" | "constructor_body" | "switch_block_statement_group" | "if_statement" | "while_statement"
                | "for_statement" | "enhanced_for_statement" | "do_statement" | "labeled_statement"
        )
    })
}

/// The body of an arrow arm of a switch expression: javac holds it as an expression, not a statement.
fn is_expression_arm(node: Node) -> bool {
    let Some(rule) = node.up().filter(|parent| parent.kind() == "switch_rule") else { return false };
    rule.up().and_then(|block| block.up()).is_some_and(|switch| !is_statement_switch(switch))
}

/// Whether a `;` is a statement of its own: the body of a statement or a statement in a block, not a separator.
fn is_empty_statement(node: Node) -> bool {
    let Some(parent) = node.up() else { return false };
    match parent.kind() {
        "block" | "constructor_body" | "switch_block_statement_group" | "labeled_statement" => true,
        "if_statement" => ["consequence", "alternative"].iter().any(|field| parent.child_by_field_name(field) == Some(node)),
        "for_statement" | "enhanced_for_statement" | "while_statement" | "do_statement" => {
            parent.child_by_field_name("body") == Some(node)
        }
        _ => false,
    }
}

/// How many javac `StatementTree`s the node stands for (a `case` and a pattern variable count too).
fn statements_of(node: Node) -> u64 {
    match node.kind() {
        "expression_statement" if is_expression_arm(node) => 0,
        "expression_statement" | "return_statement" | "throw_statement" | "break_statement" | "continue_statement"
        | "labeled_statement" | "yield_statement" | "try_statement" | "try_with_resources_statement"
        | "synchronized_statement" | "assert_statement" | "if_statement" | "for_statement" | "while_statement"
        | "do_statement" | "explicit_constructor_invocation" | "switch_label" | "type_pattern" => 1,
        "enhanced_for_statement" => 2,
        "local_variable_declaration" => {
            children(node).iter().filter(|part| part.kind() == "variable_declarator").count() as u64
        }
        "switch_expression" => u64::from(is_statement_switch(node)),
        ";" => u64::from(is_empty_statement(node)),
        "instanceof_expression" => u64::from(node.child_by_field_name("name").is_some()),
        "record_pattern_component" => u64::from(children(node).iter().any(|part| part.kind() == "identifier")),
        _ => 0,
    }
}

fn is_control(node: Node) -> bool {
    matches!(
        node.kind(),
        "if_statement" | "for_statement" | "enhanced_for_statement" | "while_statement" | "do_statement"
            | "switch_expression" | "catch_clause"
    )
}

/// Not entered by the counters: a nested class or a lambda is a unit of its own.
fn is_unit_boundary(node: Node) -> bool {
    is_class_like(node) || matches!(node.kind(), "lambda_expression" | "class_body")
}

impl Body {
    fn walk(&mut self, node: Node, depth: u64) {
        if is_unit_boundary(node) {
            return;
        }
        self.statements += statements_of(node);
        let next = if is_control(node) { depth + 1 } else { depth };
        self.max_nesting = self.max_nesting.max(next);
        match node.kind() {
            // An `else if` continues the chain of its `if` and opens no level of its own.
            "if_statement" => {
                let mut current = node;
                loop {
                    self.each(current.child_by_field_name("condition"), next);
                    self.each(current.child_by_field_name("consequence"), next);
                    match current.child_by_field_name("alternative") {
                        Some(other) if other.kind() == "if_statement" => {
                            self.statements += 1;
                            current = other;
                        }
                        other => {
                            self.each(other, next);
                            break;
                        }
                    }
                }
            }
            // A `for` header's initializers and updates, a `catch` parameter and a `try` resource are not statements of the body.
            "for_statement" => {
                self.each(node.child_by_field_name("condition"), next);
                self.each(node.child_by_field_name("body"), next);
            }
            "catch_clause" => self.each(node.child_by_field_name("body"), next),
            "try_with_resources_statement" => {
                for part in children(node).into_iter().filter(|part| part.kind() != "resource_specification") {
                    self.walk(part, next);
                }
            }
            _ => {
                for part in children(node) {
                    self.walk(part, next);
                }
            }
        }
    }

    fn each(&mut self, node: Option<Node>, depth: u64) {
        if let Some(node) = node {
            self.walk(node, depth);
        }
    }
}

/// `default`, or `case null, default`: the grammar reads the second `default` as a name.
fn is_default(file: &SourceFile, label: Node) -> bool {
    children(label).iter().any(|part| part.kind() == "default" || (part.kind() == "identifier" && file.text_of(*part) == "default"))
}

fn has_pattern(label: Node) -> bool {
    children(label).iter().any(|part| matches!(part.kind(), "pattern" | "type_pattern" | "record_pattern"))
}

/// A switch that counts once: arrow arms only, none with a block, and an expression or one with patterns.
fn is_flat(switch: Node, rules: &[Node]) -> bool {
    let Some(block) = switch.child_by_field_name("body") else { return false };
    let groups = children(block).iter().any(|part| part.kind() == "switch_block_statement_group");
    let labels: Vec<Node> = rules.iter().flat_map(|rule| children(*rule)).filter(|part| part.kind() == "switch_label").collect();
    let exhaustive = !is_statement_switch(switch) || labels.iter().any(|label| has_pattern(*label));
    exhaustive && !groups && !rules.is_empty() && rules.iter().all(|rule| !children(*rule).iter().any(|part| part.kind() == "block"))
}

struct Complexity<'f> {
    file: &'f SourceFile,
    branches: u64,
}

impl Complexity<'_> {
    fn walk(&mut self, node: Node) {
        if is_unit_boundary(node) {
            return;
        }
        match node.kind() {
            "if_statement" | "for_statement" | "enhanced_for_statement" | "while_statement" | "do_statement"
            | "catch_clause" | "ternary_expression" => self.branches += 1,
            "binary_expression" => {
                if node.child_by_field_name("operator").is_some_and(|op| matches!(op.kind(), "&&" | "||")) {
                    self.branches += 1;
                }
            }
            "switch_label" => self.branches += u64::from(!is_default(self.file, node)),
            "switch_expression" => {
                let rules: Vec<Node> = node
                    .child_by_field_name("body")
                    .map(|block| children(block).into_iter().filter(|part| part.kind() == "switch_rule").collect())
                    .unwrap_or_default();
                if is_flat(node, &rules) {
                    self.count_once(node, &rules);
                    return;
                }
            }
            _ => {}
        }
        for part in children(node) {
            self.walk(part);
        }
    }

    /// The arms of a flat switch add `min(non-default arms, 1 + guards)`, whatever their number.
    fn count_once(&mut self, switch: Node, rules: &[Node]) {
        let labels: Vec<Node> = rules.iter().flat_map(|rule| children(*rule)).filter(|part| part.kind() == "switch_label").collect();
        let counted = labels.iter().filter(|label| !is_default(self.file, **label)).count() as u64;
        let guards = labels.iter().filter(|label| children(**label).iter().any(|part| part.kind() == "guard")).count() as u64;
        self.branches += counted.min(1 + guards);
        if let Some(selector) = switch.child_by_field_name("condition") {
            self.walk(selector);
        }
        for rule in rules {
            for part in children(*rule) {
                if part.kind() == "switch_label" {
                    for guard in children(part).into_iter().filter(|inner| inner.kind() == "guard") {
                        self.walk(guard);
                    }
                } else {
                    self.walk(part);
                }
            }
        }
    }
}

struct Metrics<'f> {
    name: String,
    signature: String,
    body: Body,
    complexity: Complexity<'f>,
    parameters: usize,
    extra: Vec<(&'static str, Value)>,
}

fn measure<'f>(file: &'f SourceFile, body: Node, statements: u64) -> (Body, Complexity<'f>) {
    let mut counted = Body { statements, max_nesting: 0 };
    counted.walk(body, 0);
    let mut complexity = Complexity { file, branches: 0 };
    complexity.walk(body);
    (counted, complexity)
}

/// The lambda inside parentheses and casts, as `lambdaOf` finds it.
fn lambda_of(node: Node) -> Option<Node> {
    match node.kind() {
        "lambda_expression" => Some(node),
        "parenthesized_expression" => named_parts(node).first().and_then(|inner| lambda_of(*inner)),
        "cast_expression" => node.child_by_field_name("value").and_then(lambda_of),
        _ => None,
    }
}

fn lambda_parameters(lambda: Node) -> usize {
    match lambda.child_by_field_name("parameters") {
        None => 0,
        Some(parameters) => match parameters.kind() {
            "identifier" => 1,
            _ => named_parts(parameters).len(),
        },
    }
}

// ---- the units ----

struct Collector<'a, 't> {
    file: &'a SourceFile,
    name: &'a str,
    entries: &'a mut Vec<Value>,
    scopes: Vec<Vec<(String, Option<Node<'t>>)>>,
}

impl<'a, 't> Collector<'a, 't> {
    /// A type declaration and its members; an anonymous class is its `class_body`.
    fn visit_type(&mut self, node: Node<'t>, owner: &str) {
        let (name, members, parameters) = match node.kind() {
            "class_body" => ("<anonymous>".to_string(), named_parts(node), None),
            kind if is_class_like(node) => {
                let name = node.child_by_field_name("name").map(|n| self.file.text_of(n).to_string()).unwrap_or_default();
                let body = node.child_by_field_name("body");
                let mut members = Vec::new();
                for member in body.map(named_parts).unwrap_or_default() {
                    if kind == "enum_declaration" && member.kind() == "enum_body_declarations" {
                        members.extend(named_parts(member));
                    } else {
                        members.push(member);
                    }
                }
                (name, members, node.child_by_field_name("type_parameters"))
            }
            _ => return,
        };
        let qualified = if owner.is_empty() { name } else { format!("{owner}.{name}") };
        self.scopes.push(declared(self.file, parameters));
        for member in members {
            self.visit_member(member, &qualified);
        }
        self.scopes.pop();
    }

    fn visit_member(&mut self, node: Node<'t>, owner: &str) {
        match node.kind() {
            "method_declaration" | "constructor_declaration" | "compact_constructor_declaration" => self.visit_method(node, owner),
            "field_declaration" | "constant_declaration" => {
                let declarators: Vec<Node> = children(node).into_iter().filter(|part| part.kind() == "variable_declarator").collect();
                let count = declarators.len();
                for (at, declarator) in declarators.into_iter().enumerate() {
                    let Some(value) = declarator.child_by_field_name("value") else { continue };
                    // javac ends the last declarator of a field at its `;`.
                    let end = if at + 1 == count { node } else { declarator };
                    let name = self.file.text_of(declarator.child_by_field_name("name").expect("name"));
                    self.visit_variable(node, end, name, vec![value], Some(value), owner);
                }
            }
            // javac holds a constant as `new Kind(arguments) { body }`: the arguments count, the body is a class.
            "enum_constant" => {
                let name = self.file.text_of(node.child_by_field_name("name").expect("name"));
                let arguments: Vec<Node> = node.child_by_field_name("arguments").into_iter().collect();
                self.visit_variable(node, node, name, arguments, None, owner);
                if let Some(body) = node.child_by_field_name("body") {
                    self.visit_type(body, owner);
                }
            }
            "static_initializer" | "block" => self.visit_block(node, owner),
            _ if is_class_like(node) => self.visit_type(node, owner),
            _ => {}
        }
    }

    fn visit_method(&mut self, node: Node<'t>, owner: &str) {
        if has_modifier(node, "native") {
            return;
        }
        let body = node.child_by_field_name("body");
        let name = if node.kind() == "method_declaration" {
            self.file.text_of(node.child_by_field_name("name").expect("name")).to_string()
        } else {
            owner.rsplit('.').next().unwrap_or(owner).to_string()
        };
        let own = declared(self.file, node.child_by_field_name("type_parameters"));
        self.report(node, body, owner, &name, &own);
        self.scopes.push(own);
        if let Some(body) = body {
            self.nested(body, owner, &format!("{owner}.{name}"));
        }
        self.scopes.pop();
    }

    /// The parameters of a method; a compact constructor takes the components of its record.
    fn parameters_of(&self, node: Node<'t>) -> Vec<Node<'t>> {
        let list = if node.kind() == "compact_constructor_declaration" {
            node.up().and_then(|body| body.up()).and_then(|record| record.child_by_field_name("parameters"))
        } else {
            node.child_by_field_name("parameters")
        };
        list.map(|list| {
            named_parts(list).into_iter().filter(|part| matches!(part.kind(), "formal_parameter" | "spread_parameter")).collect()
        })
        .unwrap_or_default()
    }

    /// The type of a parameter as javac holds it: arrays for `[]` after the name and for `...`.
    fn type_of(&self, parameter: Node<'t>) -> (Node<'t>, usize) {
        if parameter.kind() == "spread_parameter" {
            let parts = named_parts(parameter);
            let kind = parts.iter().find(|part| !matches!(part.kind(), "modifiers" | "variable_declarator" | "annotation" | "marker_annotation"));
            let declarator = parts.iter().find(|part| part.kind() == "variable_declarator");
            let extra = array_dimensions(declarator.and_then(|d| d.child_by_field_name("dimensions")));
            return (*kind.expect("type"), 1 + extra);
        }
        let kind = parameter.child_by_field_name("type").expect("type");
        (kind, array_dimensions(parameter.child_by_field_name("dimensions")))
    }

    fn report(&mut self, node: Node<'t>, body: Option<Node<'t>>, owner: &str, name: &str, own: &[(String, Option<Node<'t>>)]) {
        let nothing = || (Body::default(), Complexity { file: self.file, branches: 0 });
        let (counted, complexity) = body.map_or_else(nothing, |body| measure(self.file, body, 0));
        let mut variables: Variables = HashMap::new();
        for (scope_name, bound) in self.scopes.iter().flatten().chain(own.iter()) {
            variables.insert(scope_name.clone(), *bound);
        }
        let parameters = self.parameters_of(node);
        let mut printed = Vec::new();
        let mut erased = Vec::new();
        for parameter in &parameters {
            let (kind, extra) = self.type_of(*parameter);
            let brackets = "[]".repeat(extra);
            printed.push(format!("{}{brackets}", print_type(self.file, kind)));
            erased.push(Value::String(format!("{}{brackets}", erased_name(self.file, kind, &variables))));
        }
        let mut extra = vec![("parameterTypes", Value::Array(erased))];
        if body.is_none() {
            extra.push(("declaration", Value::Bool(true)));
        }
        if is_private_empty_constructor(node, parameters.len()) {
            extra.push(("privateEmptyConstructor", Value::Bool(true)));
        }
        if super::helpers::annotation_names(self.file, node).iter().any(|name| matches!(*name, "Override" | "java.lang.Override")) {
            extra.push(("override", Value::Bool(true)));
        }
        if super::bound_parameters::all_bound(self.file, &parameters) {
            extra.push(("boundParameters", Value::Bool(true)));
        }
        if super::bound_parameters::derived_query(self.file, node) {
            extra.push(("derivedQuery", Value::Bool(true)));
        }
        let metrics = Metrics {
            name: format!("{owner}.{name}"),
            signature: format!("{owner}.{name}({})", printed.join(", ")),
            body: counted,
            complexity,
            parameters: parameters.len(),
            extra,
        };
        self.add(node, node, metrics);
    }

    /// A variable with an initializer: a lambda is a unit of its own, anything else an entry only when it branches.
    fn visit_variable(&mut self, start: Node<'t>, end: Node<'t>, name: &str, initializer: Vec<Node<'t>>, value: Option<Node<'t>>, owner: &str) {
        let scope = format!("{owner}.{name}");
        if let Some(lambda) = value.and_then(lambda_of) {
            self.lambda_unit(lambda, owner, &scope);
            return;
        }
        let mut counted = Body { statements: 1, max_nesting: 0 };
        let mut complexity = Complexity { file: self.file, branches: 0 };
        for part in &initializer {
            counted.walk(*part, 0);
            complexity.walk(*part);
        }
        if complexity.branches > 0 || counted.max_nesting > 0 {
            let metrics = Metrics {
                name: scope.clone(),
                signature: scope.clone(),
                body: counted,
                complexity,
                parameters: 0,
                extra: vec![("initializer", Value::Bool(true))],
            };
            self.add(start, end, metrics);
        }
        for part in &initializer {
            self.nested(*part, owner, &scope);
        }
    }

    fn visit_block(&mut self, node: Node<'t>, owner: &str) {
        let is_static = node.kind() == "static_initializer";
        let block = if is_static { children(node).into_iter().find(|part| part.kind() == "block") } else { Some(node) };
        let Some(block) = block else { return };
        let scope = format!("{owner}{}", if is_static { ".<clinit>" } else { ".<init>" });
        if children(block).iter().any(|part| !is_comment(*part) && !matches!(part.kind(), "{" | "}")) {
            let (counted, complexity) = measure(self.file, block, 0);
            let metrics = Metrics {
                name: scope.clone(),
                signature: scope.clone(),
                body: counted,
                complexity,
                parameters: 0,
                extra: vec![("initializer", Value::Bool(true))],
            };
            self.add(node, node, metrics);
        }
        self.nested(block, owner, &scope);
    }

    fn lambda_unit(&mut self, lambda: Node<'t>, owner: &str, scope: &str) {
        let body = lambda.child_by_field_name("body").expect("lambda body");
        let (counted, complexity) = measure(self.file, body, u64::from(body.kind() != "block"));
        let metrics = Metrics {
            name: scope.to_string(),
            signature: scope.to_string(),
            body: counted,
            complexity,
            parameters: lambda_parameters(lambda),
            extra: vec![("lambda", Value::Bool(true))],
        };
        self.add(lambda, lambda, metrics);
        self.nested(body, owner, scope);
    }

    /// Finds the classes and lambdas below a unit's body; each is a unit of its own.
    fn nested(&mut self, node: Node<'t>, owner: &str, scope: &str) {
        match node.kind() {
            _ if is_class_like(node) => self.visit_type(node, owner),
            "class_body" => self.visit_type(node, owner),
            "lambda_expression" => self.lambda_unit(node, owner, &format!("{scope}.<lambda>")),
            "variable_declarator" => {
                let lambda = node.child_by_field_name("value").and_then(lambda_of);
                match lambda {
                    Some(lambda) => {
                        let name = self.file.text_of(node.child_by_field_name("name").expect("name"));
                        self.lambda_unit(lambda, owner, &format!("{scope}.{name}"));
                    }
                    None => self.nested_children(node, owner, scope),
                }
            }
            _ => self.nested_children(node, owner, scope),
        }
    }

    fn nested_children(&mut self, node: Node<'t>, owner: &str, scope: &str) {
        for part in children(node) {
            self.nested(part, owner, scope);
        }
    }

    fn add(&mut self, start: Node, end: Node, metrics: Metrics) {
        let first = line_of(start);
        let last = end_line_of(end);
        let mut entry = Map::new();
        entry.insert("file".into(), json!(self.name));
        entry.insert("name".into(), json!(metrics.name));
        entry.insert("start".into(), json!(first));
        entry.insert("end".into(), json!(last));
        entry.insert("lines".into(), json!(last - first + 1));
        entry.insert("statements".into(), json!(metrics.body.statements));
        entry.insert("maxControlNesting".into(), json!(metrics.body.max_nesting));
        entry.insert("parameters".into(), json!(metrics.parameters));
        entry.insert("complexity".into(), json!(1 + metrics.complexity.branches));
        entry.insert("signature".into(), json!(metrics.signature));
        for (key, value) in metrics.extra {
            entry.insert(key.into(), value);
        }
        self.entries.push(Value::Object(entry));
    }
}

fn has_modifier(node: Node, word: &str) -> bool {
    children(node).iter().any(|part| part.kind() == "modifiers" && children(*part).iter().any(|own| own.kind() == word))
}

fn is_private_empty_constructor(node: Node, parameters: usize) -> bool {
    if node.kind() == "method_declaration" || parameters != 0 {
        return false;
    }
    let private = has_modifier(node, "private");
    let body = node.child_by_field_name("body");
    private
        && body.is_some_and(|body| {
            children(body).iter().filter(|part| !is_comment(**part) && !matches!(part.kind(), "{" | "}")).all(|statement| {
                statement.kind() == "explicit_constructor_invocation"
                    && statement.child_by_field_name("constructor").is_some_and(|word| word.kind() == "super")
                    && statement.child_by_field_name("object").is_none()
                    && statement.child_by_field_name("arguments").is_none_or(|list| named_parts(list).is_empty())
            })
        })
}

// ---- the classes of a file ----

struct ClassCollector<'a> {
    file: &'a SourceFile,
    name: &'a str,
    classes: &'a mut Vec<Value>,
}

impl ClassCollector<'_> {
    /// Every named type, wherever it sits; an anonymous class passes its members on under the owner it was found in.
    fn scan(&mut self, node: Node, owner: &str) {
        if is_class_like(node) {
            let simple = node.child_by_field_name("name").map(|n| self.file.text_of(n).to_string()).unwrap_or_default();
            let qualified = if owner.is_empty() { simple } else { format!("{owner}.{simple}") };
            let members = members_of(node);
            self.describe(node, &qualified, &members);
            for member in members {
                self.scan(member, &qualified);
            }
            return;
        }
        for part in children(node) {
            self.scan(part, owner);
        }
    }

    fn describe(&mut self, node: Node, name: &str, members: &[Node]) {
        let kind = match node.kind() {
            "class_declaration" => "class",
            "interface_declaration" => "interface",
            "enum_declaration" => "enum",
            "record_declaration" => "record",
            _ => "annotation",
        };
        let in_interface = matches!(kind, "interface" | "annotation");
        let mut methods = 0;
        let mut fields = 0;
        for member in members {
            match member.kind() {
                "method_declaration" | "annotation_type_element_declaration" => methods += 1,
                "field_declaration" | "constant_declaration" if !in_interface && !has_static(*member) => {
                    fields += children(*member).iter().filter(|part| part.kind() == "variable_declarator").count();
                }
                _ => {}
            }
        }
        if kind == "record" {
            if let Some(header) = node.child_by_field_name("parameters") {
                fields += named_parts(header).iter().filter(|part| matches!(part.kind(), "formal_parameter" | "spread_parameter")).count();
            }
        }
        let mut entry = Map::new();
        entry.insert("file".into(), json!(self.name));
        entry.insert("name".into(), json!(name));
        entry.insert("start".into(), json!(line_of(node)));
        entry.insert("kind".into(), json!(kind));
        entry.insert("methods".into(), json!(methods));
        entry.insert("fields".into(), json!(fields));
        if kind == "class" {
            if let Some(extended) = node.child_by_field_name("superclass").and_then(|clause| named_parts(clause).into_iter().next()) {
                let raw = if extended.kind() == "generic_type" { named_parts(extended)[0] } else { extended };
                entry.insert("extends".into(), json!(print_type(self.file, raw)));
            }
        }
        self.classes.push(Value::Object(entry));
    }
}

fn has_static(member: Node) -> bool {
    children(member).iter().any(|part| part.kind() == "modifiers" && children(*part).iter().any(|word| word.kind() == "static"))
}

fn members_of(node: Node) -> Vec<Node> {
    let mut members = Vec::new();
    for member in node.child_by_field_name("body").map(named_parts).unwrap_or_default() {
        if member.kind() == "enum_body_declarations" {
            members.extend(named_parts(member));
        } else {
            members.push(member);
        }
    }
    members
}
