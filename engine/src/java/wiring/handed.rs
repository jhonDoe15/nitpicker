//! The collaborators a class is handed: an instance field whose value a constructor takes as a parameter, a record
//! component, an injected field, or a `final` field that a Lombok constructor takes.
use crate::engine::source::{SourceFile, children, walk};
use crate::java::helpers::{annotation_names, declarators, has_modifier, simple_name};
use crate::java::types::index::TypeIndex;
use crate::java::types::scope::{FileScope, Resolver};
use std::collections::HashSet;
use tree_sitter::Node;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Clock,
    Random,
    SecureRandom,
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
    /// Passed on to the superclass: `field` names the constructor parameter.
    pub inherited: bool,
}

const TYPES: &[(&str, Kind)] = &[
    ("java.time.Clock", Kind::Clock),
    ("java.util.Random", Kind::Random),
    ("java.security.SecureRandom", Kind::SecureRandom),
    ("java.util.random.RandomGenerator", Kind::Random),
    ("java.util.concurrent.Executor", Kind::Executor),
    ("java.util.concurrent.ExecutorService", Kind::Executor),
    ("java.net.http.HttpClient", Kind::HttpClient),
    ("okhttp3.OkHttpClient", Kind::OkHttp),
    ("org.springframework.web.client.RestTemplate", Kind::RestTemplate),
    ("org.springframework.web.client.RestClient", Kind::RestClient),
    (
        "org.springframework.web.reactive.function.client.WebClient",
        Kind::WebClient,
    ),
    ("com.fasterxml.jackson.databind.ObjectMapper", Kind::Mapper),
    ("tools.jackson.databind.ObjectMapper", Kind::Mapper),
    ("tools.jackson.databind.json.JsonMapper", Kind::Mapper),
    ("com.fasterxml.jackson.databind.json.JsonMapper", Kind::Mapper),
];
const INJECTED: &[&str] = &["Autowired", "Inject", "Resource"];
const LOMBOK_ALL: &[&str] = &["AllArgsConstructor", "Value"];
const LOMBOK_FINAL: &[&str] = &["RequiredArgsConstructor", "Data"];

fn annotated(file: &SourceFile, node: Node, names: &[&str]) -> bool {
    annotation_names(file, node)
        .iter()
        .any(|found| names.contains(&simple_name(found)))
}

pub fn of(file: &SourceFile, scope: &FileScope, index: &TypeIndex, class: Node) -> Vec<Handed> {
    let Some(name) = scope.names.get(&class.id()) else {
        return Vec::new();
    };
    if class.kind() == "record_declaration" {
        return components(file, index, name, class);
    }
    let Some(body) = class.child_by_field_name("body") else {
        return Vec::new();
    };
    let assigned = assigned_from_parameters(file, &Resolver::new(index, file, scope), body);
    let mut found = Vec::new();
    for declaration in members(body, "field_declaration") {
        if has_modifier(declaration, "static") {
            continue;
        }
        let injected = annotated(file, declaration, INJECTED);
        for declarator in declarators(declaration) {
            let Some(field) = declarator.child_by_field_name("name").map(|name| file.text_of(name)) else {
                continue;
            };
            let Some(kind) = kind_of(index, name, field) else {
                continue;
            };
            let is_final = has_modifier(declaration, "final");
            let unset = declarator.child_by_field_name("value").is_none();
            let by_lombok =
                unset && (annotated(file, class, LOMBOK_ALL) || is_final && annotated(file, class, LOMBOK_FINAL));
            if injected || by_lombok || assigned.contains(&(field.to_string(), kind)) {
                found.push(Handed {
                    kind,
                    field: field.to_string(),
                    inherited: false,
                });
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
        let Some(list) = constructor.child_by_field_name("parameters") else {
            continue;
        };
        for parameter in children(list)
            .into_iter()
            .filter(|part| part.kind() == "formal_parameter")
        {
            let Some(name) = parameter.child_by_field_name("name").map(|name| file.text_of(name)) else {
                continue;
            };
            let Some(written) = parameter.child_by_field_name("type") else {
                continue;
            };
            let Some(kind) = resolver
                .class_name(written, file.text_of(written))
                .and_then(|class| collaborator(&class))
            else {
                continue;
            };
            if passed.contains(name) && !found.iter().any(|held| held.kind == kind) {
                found.push(Handed {
                    kind,
                    field: name.to_string(),
                    inherited: true,
                });
            }
        }
    }
}

fn passed_up<'f>(file: &'f SourceFile, constructor: Node) -> HashSet<&'f str> {
    let mut passed = HashSet::new();
    walk(constructor, |node| {
        let is_super = node.kind() == "explicit_constructor_invocation"
            && node
                .child_by_field_name("constructor")
                .is_some_and(|called| called.kind() == "super");
        let Some(arguments) = node.child_by_field_name("arguments").filter(|_| is_super) else {
            return;
        };
        passed.extend(
            children(arguments)
                .into_iter()
                .filter(|part| part.kind() == "identifier")
                .map(|part| file.text_of(part)),
        );
    });
    passed
}

fn collaborator(class: &str) -> Option<Kind> {
    TYPES.iter().find(|(name, _)| *name == class).map(|(_, kind)| *kind)
}

fn members<'t>(body: Node<'t>, kind: &str) -> Vec<Node<'t>> {
    let direct = children(body).into_iter().flat_map(|child| {
        if child.kind() == "enum_body_declarations" {
            children(child)
        } else {
            vec![child]
        }
    });
    direct.filter(|child| child.kind() == kind).collect()
}

fn kind_of(index: &TypeIndex, class: &str, field: &str) -> Option<Kind> {
    let (owner, found) = index.field(class, field)?;
    let written = found.kind.name();
    (owner.name == class).then(|| collaborator(&written)).flatten()
}

fn components(file: &SourceFile, index: &TypeIndex, name: &str, record: Node) -> Vec<Handed> {
    let Some(list) = record.child_by_field_name("parameters") else {
        return Vec::new();
    };
    let found = children(list)
        .into_iter()
        .filter(|part| part.kind() == "formal_parameter")
        .filter_map(|part| {
            let field = file.text_of(part.child_by_field_name("name")?);
            Some(Handed {
                kind: kind_of(index, name, field)?,
                field: field.to_string(),
                inherited: false,
            })
        });
    found.collect()
}

/// The kinds of collaborator that a parameter's type names, on its own or as a type argument.
fn kinds(file: &SourceFile, resolver: &Resolver, parameter: Node) -> Vec<Kind> {
    let mut found = Vec::new();
    let Some(written) = parameter.child_by_field_name("type") else {
        return found;
    };
    walk(written, |part| {
        if matches!(part.kind(), "type_identifier" | "scoped_type_identifier") {
            found.extend(
                resolver
                    .class_name(part, file.text_of(part))
                    .and_then(|class| collaborator(&class)),
            );
        }
    });
    found
}

/// Fields that a constructor assigns from an expression naming a parameter of the field's own kind of collaborator.
fn assigned_from_parameters(file: &SourceFile, resolver: &Resolver, body: Node) -> HashSet<(String, Kind)> {
    let mut found = HashSet::new();
    for constructor in members(body, "constructor_declaration") {
        let Some(list) = constructor.child_by_field_name("parameters") else {
            continue;
        };
        let mut parameters = HashSet::new();
        let mut names = HashSet::new();
        for parameter in children(list) {
            let Some(name) = parameter.child_by_field_name("name").map(|name| file.text_of(name)) else {
                continue;
            };
            names.insert(name);
            parameters.extend(kinds(file, resolver, parameter).into_iter().map(|kind| (name, kind)));
        }
        walk(constructor, |node| {
            if node.kind() != "assignment_expression" {
                return;
            }
            let (Some(left), Some(right)) = (node.child_by_field_name("left"), node.child_by_field_name("right"))
            else {
                return;
            };
            let field = match left.kind() {
                "field_access" => left.child_by_field_name("field").map(|field| file.text_of(field)),
                "identifier" => Some(file.text_of(left)).filter(|name| !names.contains(name)),
                _ => None,
            };
            let Some(field) = field else { return };
            walk(right, |part| {
                if part.kind() == "identifier" {
                    let named = parameters.iter().filter(|(name, _)| *name == file.text_of(part));
                    found.extend(named.map(|(_, kind)| (field.to_string(), *kind)));
                }
            });
        });
    }
    found
}
