//! What a finding says, and what it is known by.
use super::project::File;
use super::types::{Lost, METHOD};
use oxc_ast::AstKind;
use oxc_ast::ast::PropertyKey;
use oxc_semantic::NodeId;

const NAMED: usize = 3;
/// The kinds that a structured clone keeps.
const CLONED: [&str; 8] = [
    "Date",
    "Map",
    "Set",
    "ReadonlyMap",
    "ReadonlySet",
    "RegExp",
    "Uint8Array",
    "bigint",
];
const UNNAMED: &str = "The type of this value";

fn shown(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let inner = flat
        .strip_prefix("Promise<")
        .and_then(|rest| rest.strip_suffix('>'))
        .unwrap_or(&flat);
    if inner.chars().count() > 60 {
        UNNAMED.to_string()
    } else {
        format!("`{inner}`")
    }
}

/// Where the values that JSON cannot hold are, for each kind.
fn places(lost: &[Lost], kinds: &[&str]) -> String {
    let told = kinds.iter().map(|kind| {
        let paths: Vec<&Lost> = lost
            .iter()
            .filter(|each| each.kind == *kind && !each.path.is_empty())
            .collect();
        if paths.is_empty() {
            return format!("to hold a `{kind}`");
        }
        let named: Vec<String> = paths
            .iter()
            .take(NAMED)
            .map(|each| format!("`{}`", each.path.join(".")))
            .collect();
        let more = if paths.len() > NAMED {
            format!(" and {} more", paths.len() - NAMED)
        } else {
            String::new()
        };
        let named = named.join(", ");
        if *kind == METHOD {
            let many = if paths.len() > 1 { "methods" } else { "method" };
            format!("with the {many} {named}{more}")
        } else {
            format!("with a `{kind}` in {named}{more}")
        }
    });
    told.collect::<Vec<_>>().join(" and ")
}

fn arrives(kind: &str) -> String {
    match kind {
        METHOD => "an instance of a class arrives as a plain object".to_string(),
        "bigint" => "a `bigint` arrives as a string or a number".to_string(),
        "Date" | "URL" | "Decimal" => format!("a `{kind}` arrives as a string"),
        kind => format!("a `{kind}` arrives as a plain object"),
    }
}

pub fn message(written: &str, lost: &[Lost], copied: bool) -> String {
    let mut kinds: Vec<&str> = Vec::new();
    for each in lost {
        if !kinds.contains(&each.kind) {
            kinds.push(each.kind);
        }
    }
    kinds.sort_by_key(|kind| *kind != METHOD);
    let real: Vec<String> = kinds.iter().map(|kind| arrives(kind)).collect();
    let fails = match kinds.as_slice() {
        [METHOD] => "calling it throws",
        ["bigint"] => "calculating with it goes wrong",
        _ => "its methods throw",
    };
    let name = shown(written);
    let fix = if kinds == [METHOD] && name == UNNAMED {
        "Make an instance of the class where the value is read, or declare what JSON holds.".to_string()
    } else if kinds == [METHOD] {
        format!("Make a {name} of it where the value is read, or declare what JSON holds.")
    } else if copied && kinds.iter().all(|kind| CLONED.contains(kind)) {
        "Copy the value with `structuredClone`, which keeps it.".to_string()
    } else {
        "Convert it where the value is read, or declare what JSON holds.".to_string()
    };
    format!(
        "{name} is declared {}, but this value comes from JSON, where {}, so {fails}. {fix}",
        places(lost, &kinds),
        real.join(" and "),
    )
}

fn key(key: &PropertyKey) -> Option<String> {
    key.static_name()
        .and_then(|name| name.into_cow_str())
        .map(std::borrow::Cow::into_owned)
}

/// The function, method or variable that the node stands in, such as `Store.load`.
pub fn subject(file: &File, id: NodeId) -> String {
    let nodes = file.nodes.semantic.nodes();
    let mut function = None;
    let mut holder = None;
    let mut variable = None;
    let mut inside = false;
    for kind in std::iter::once(nodes.kind(id)).chain(nodes.ancestor_kinds(id)) {
        let name = match kind {
            AstKind::Function(found) => {
                inside = true;
                found.id.as_ref().map(|id| id.name.to_string())
            }
            AstKind::ArrowFunctionExpression(_) => {
                inside = true;
                None
            }
            AstKind::MethodDefinition(method) => key(&method.key),
            AstKind::ObjectProperty(property) if inside && function.is_none() => key(&property.key),
            AstKind::VariableDeclarator(declarator) => {
                let name = declarator.id.get_binding_identifier().map(|id| id.name.to_string());
                let made = declarator
                    .init
                    .as_ref()
                    .is_some_and(|init| init.get_inner_expression().is_function());
                if !made {
                    variable = name.clone().or(variable);
                    if function.is_some() {
                        holder = holder.or(name);
                    }
                    continue;
                }
                name
            }
            AstKind::Class(class) => {
                holder = holder.or_else(|| class.id.as_ref().map(|id| id.name.to_string()));
                continue;
            }
            _ => continue,
        };
        if function.is_none() {
            function = name;
        }
    }
    match (holder, function.or(variable)) {
        (Some(holder), Some(name)) if holder != name => format!("{holder}.{name}"),
        (_, Some(name)) => name,
        (Some(holder), None) => holder,
        (None, None) => "module".to_string(),
    }
}
