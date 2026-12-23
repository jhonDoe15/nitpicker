//! The collaborators a class is handed: an instance field whose value a constructor takes as a parameter, a record
//! component, an injected field, or a `final` field that a Lombok constructor takes.
use crate::engine::source::{SourceFile, children, parent, walk};
use crate::java::helpers::{annotation_names, declarators, has_modifier};
use crate::java::types::index::TypeIndex;
use crate::java::types::scope::{FileScope, Resolver};
use std::collections::HashSet;
use tree_sitter::Node;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Clock,
    Random,
    Executor,
    HttpClient,
    OkHttp,
    RestTemplate,
    RestClient,
    WebClient,
    Mapper,
}

pub struct Handed {
    pub kind: Kind,
    pub field: String,
}

const TYPES: &[(&str, Kind)] = &[
    ("java.time.Clock", Kind::Clock),
    ("java.util.Random", Kind::Random),
    ("java.security.SecureRandom", Kind::Random),
    ("java.util.random.RandomGenerator", Kind::Random),
    ("java.util.concurrent.Executor", Kind::Executor),
    ("java.util.concurrent.ExecutorService", Kind::Executor),
    ("java.net.http.HttpClient", Kind::HttpClient),
    ("okhttp3.OkHttpClient", Kind::OkHttp),
    ("org.springframework.web.client.RestTemplate", Kind::RestTemplate),
    ("org.springframework.web.client.RestClient", Kind::RestClient),
    ("org.springframework.web.reactive.function.client.WebClient", Kind::WebClient),
    ("com.fasterxml.jackson.databind.ObjectMapper", Kind::Mapper),
    ("tools.jackson.databind.ObjectMapper", Kind::Mapper),
    ("tools.jackson.databind.json.JsonMapper", Kind::Mapper),
];
const INJECTED: &[&str] = &["Autowired", "Inject", "Resource"];
const LOMBOK_ALL: &[&str] = &["AllArgsConstructor", "Value"];
const LOMBOK_FINAL: &[&str] = &["RequiredArgsConstructor", "Data"];

fn simple(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

fn annotated(file: &SourceFile, node: Node, names: &[&str]) -> bool {
    annotation_names(file, node).iter().any(|found| names.contains(&simple(found)))
}

pub fn of(file: &SourceFile, scope: &FileScope, index: &TypeIndex, class: Node) -> Vec<Handed> {
    let Some(name) = scope.names.get(&class.id()) else { return Vec::new() };
    if class.kind() == "record_declaration" {
        return components(file, index, name, class);
    }
    let Some(body) = class.child_by_field_name("body") else { return Vec::new() };
    let assigned = assigned_from_parameters(file, body);
    let mut found = Vec::new();
    for declaration in members(body, "field_declaration") {
        if has_modifier(declaration, "static") {
            continue;
        }
        let injected = annotated(file, declaration, INJECTED);
        for declarator in declarators(declaration) {
            let Some(field) = declarator.child_by_field_name("name").map(|name| file.text_of(name)) else { continue };
            let Some(kind) = kind_of(index, name, field) else { continue };
            let is_final = has_modifier(declaration, "final");
            let unset = declarator.child_by_field_name("value").is_none();
            let by_lombok = unset && (annotated(file, class, LOMBOK_ALL) || is_final && annotated(file, class, LOMBOK_FINAL));
            if injected || by_lombok || assigned.contains(field) {
                found.push(Handed { kind, field: field.to_string() });
            }
        }
    }
    inherited(file, scope, index, body, &mut found);
    found
}

/// A collaborator that a constructor takes and passes to `super(...)`: the class is given it too, whatever the field
/// of the superclass is called.
fn inherited(file: &SourceFile, scope: &FileScope, index: &TypeIndex, body: Node, found: &mut Vec<Handed>) {
    for constructor in members(body, "constructor_declaration") {
        let resolver = Resolver::new(index, file, scope);
        let passed = passed_up(file, constructor);
        let Some(list) = constructor.child_by_field_name("parameters") else { continue };
        for parameter in children(list).into_iter().filter(|part| part.kind() == "formal_parameter") {
            let Some(name) = parameter.child_by_field_name("name").map(|name| file.text_of(name)) else { continue };
            let Some(written) = parameter.child_by_field_name("type") else { continue };
            let Some(kind) = resolver.class_name(written, file.text_of(written)).and_then(|class| collaborator(&class)) else { continue };
            if passed.contains(name) && !found.iter().any(|held| held.kind == kind) {
                found.push(Handed { kind, field: name.to_string() });
            }
        }
    }
}

fn passed_up<'f>(file: &'f SourceFile, constructor: Node) -> HashSet<&'f str> {
    let mut passed = HashSet::new();
    walk(constructor, |node| {
        let is_super = node.kind() == "explicit_constructor_invocation"
            && node.child_by_field_name("constructor").is_some_and(|called| called.kind() == "super");
        let Some(arguments) = node.child_by_field_name("arguments").filter(|_| is_super) else { return };
        passed.extend(children(arguments).into_iter().filter(|part| part.kind() == "identifier").map(|part| file.text_of(part)));
    });
    passed
}

fn collaborator(class: &str) -> Option<Kind> {
    TYPES.iter().find(|(name, _)| *name == class).map(|(_, kind)| *kind)
}

fn members<'t>(body: Node<'t>, kind: &str) -> Vec<Node<'t>> {
    let direct = children(body).into_iter().flat_map(|child| if child.kind() == "enum_body_declarations" { children(child) } else { vec![child] });
    direct.filter(|child| child.kind() == kind).collect()
}

fn kind_of(index: &TypeIndex, class: &str, field: &str) -> Option<Kind> {
    let (owner, found) = index.field(class, field)?;
    let written = found.kind.name();
    (owner.name == class).then(|| collaborator(&written)).flatten()
}

fn components(file: &SourceFile, index: &TypeIndex, name: &str, record: Node) -> Vec<Handed> {
    let Some(list) = record.child_by_field_name("parameters") else { return Vec::new() };
    let found = children(list).into_iter().filter(|part| part.kind() == "formal_parameter").filter_map(|part| {
        let field = file.text_of(part.child_by_field_name("name")?);
        Some(Handed { kind: kind_of(index, name, field)?, field: field.to_string() })
    });
    found.collect()
}

/// Fields that a constructor of the class assigns from an expression that names one of its parameters.
fn assigned_from_parameters(file: &SourceFile, body: Node) -> HashSet<String> {
    let mut found = HashSet::new();
    for constructor in members(body, "constructor_declaration") {
        let Some(list) = constructor.child_by_field_name("parameters") else { continue };
        let parameters: HashSet<&str> =
            children(list).into_iter().filter_map(|part| part.child_by_field_name("name")).map(|name| file.text_of(name)).collect();
        walk(constructor, |node| {
            if node.kind() != "assignment_expression" || parent(node).is_none() {
                return;
            }
            let (Some(left), Some(right)) = (node.child_by_field_name("left"), node.child_by_field_name("right")) else { return };
            let field = match left.kind() {
                "field_access" => left.child_by_field_name("field").map(|field| file.text_of(field)),
                "identifier" => Some(file.text_of(left)).filter(|name| !parameters.contains(name)),
                _ => None,
            };
            let mut from_parameter = false;
            walk(right, |part| from_parameter |= part.kind() == "identifier" && parameters.contains(file.text_of(part)));
            found.extend(field.filter(|_| from_parameter).map(str::to_string));
        });
    }
    found
}
