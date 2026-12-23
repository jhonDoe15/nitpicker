use super::declared::Table;
use super::{Request, Unit, uses, values};
use crate::context::calls::{Call, LibraryCall};
use crate::engine::source::walk;
use crate::java::fields::Fields;
use crate::java::types::expr::{self, Receiver};
use crate::java::types::model::Type;
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{Resolver, enclosing_types};
use tree_sitter::Node;

#[derive(Default)]
pub struct Found {
    pub calls: Vec<(usize, Call)>,
    pub refused: Vec<(usize, &'static str)>,
    pub strings: Vec<String>,
    pub library: Vec<LibraryCall>,
}

pub struct Site<'a> {
    pub project: &'a JavaProject,
    pub unit: &'a Unit,
    pub resolver: Resolver<'a>,
    pub table: &'a Table,
    pub request_library: &'a [String],
}

fn caller(site: &Site, node: Node) -> String {
    let mut current = crate::engine::source::parent(node);
    let mut member = None;
    while let Some(at) = current {
        if matches!(at.kind(), "method_declaration" | "constructor_declaration") {
            member = at.field("name").map(|name| site.unit.file.text_of(name).to_string());
            break;
        }
        current = crate::engine::source::parent(at);
    }
    let class = enclosing_types(&site.unit.scope, node).into_iter().next().unwrap_or_default();
    let package = format!("{}.", site.unit.scope.package);
    let class = class.strip_prefix(&package).unwrap_or(&class).to_string();
    match member {
        Some(member) => format!("{class}.{member}"),
        None => class,
    }
}

fn record(site: &Site, node: Node, arguments: Node) -> Call {
    let (uses, catch) = uses::of(site, node);
    Call {
        file: site.unit.relative.clone(),
        line: arguments.start_position().row + 1,
        caller: caller(site, node),
        test: site.unit.test,
        args: values::arguments(site, arguments),
        uses,
        catch,
        awaited: false,
    }
}

fn related(site: &Site, owner: &str, class: &str) -> bool {
    let index = &site.project.index;
    !index.has(owner)
        || !index.complete(owner)
        || owner == class
        || index.is_subtype(class, owner)
        || index.is_subtype(owner, class)
}

fn owners(site: &Site, object: Option<Node>, node: Node) -> Option<Vec<String>> {
    let Some(object) = object else {
        let imported = site.unit.file.text.contains("import static");
        return (!imported).then(|| enclosing_types(&site.unit.scope, node));
    };
    match site.resolver.receiver(object)? {
        Receiver::Static(owner) | Receiver::Value(Type::Class(owner, _)) => Some(vec![owner]),
        _ => None,
    }
}

fn candidates(site: &Site, name: &str, count: Option<usize>, owners: Option<Vec<String>>) -> Vec<usize> {
    let fits = |at: &usize| {
        let declared = &site.table.list[*at];
        let arity = count.is_none_or(|count| {
            declared.erased.len() == count || (declared.varargs && count + 1 >= declared.erased.len())
        });
        arity && owners.as_ref().is_none_or(|owners| owners.iter().any(|owner| related(site, owner, &declared.class)))
    };
    site.table.named(name).iter().copied().filter(fits).collect()
}

fn library(site: &Site, resolved: &expr::Call, constructs: bool, call: impl FnOnce() -> Call) -> Option<LibraryCall> {
    if site.project.index.from_source(&resolved.declaring) {
        return None;
    }
    let info = site.project.index.get(&resolved.declaring)?;
    let package = info.package.clone();
    let class = info.name.strip_prefix(&format!("{package}.")).unwrap_or(&info.name);
    let wanted = &site.request_library;
    let listed = wanted.is_empty() || wanted.iter().any(|prefix| info.name.starts_with(prefix.as_str()));
    let member = if constructs { class.to_string() } else { format!("{class}.{}", resolved.method.name) };
    listed.then(|| LibraryCall { package, member, constructs, call: call() })
}

fn invocation(site: &Site, node: Node, found: &mut Found) {
    let (Some(name), Some(arguments)) = (node.field("name"), node.field("arguments")) else { return };
    let name = site.unit.file.text_of(name);
    let Some(resolved) = site.resolver.resolve_call(node) else {
        let count = values::listed(arguments).len();
        let owners = owners(site, node.field("object"), node);
        let possible = candidates(site, name, Some(count), owners);
        found.refused.extend(possible.into_iter().map(|at| (at, "a call to it does not resolve")));
        return;
    };
    let erased: Vec<String> = resolved.method.parameters.iter().map(Type::name).collect();
    match site.table.find(&resolved.declaring, &resolved.method.name, &erased) {
        Some(at) => found.calls.push((at, record(site, node, arguments))),
        None => found.library.extend(library(site, &resolved, false, || record(site, node, arguments))),
    }
}

fn creation(site: &Site, node: Node, found: &mut Found) {
    let Some(arguments) = node.field("arguments") else { return };
    let Some(resolved) = site.resolver.resolve_constructor(node) else { return };
    found.library.extend(library(site, &resolved, true, || record(site, node, arguments)));
}

fn reference(site: &Site, node: Node, found: &mut Found) {
    let Some(last) = crate::engine::source::children(node).last().copied() else { return };
    let name = site.unit.file.text_of(last);
    let owners = site.resolver.reference_owner(node).and_then(|(owner, _)| match owner {
        Type::Class(owner, _) => Some(vec![owner]),
        _ => None,
    });
    let possible = candidates(site, name, None, owners);
    found.refused.extend(possible.into_iter().map(|at| (at, "used as a value")));
}

fn string(site: &Site, node: Node, found: &mut Found) {
    let Some(value) = expr::literal_text(&site.unit.file, node) else { return };
    let mut rest = value.as_str();
    let mut before = ' ';
    while let Some(start) = rest.find(|letter: char| letter.is_alphanumeric() || letter == '_') {
        before = rest[..start].chars().last().unwrap_or(before);
        let tail = &rest[start..];
        let end = tail.find(|letter: char| !(letter.is_alphanumeric() || letter == '_')).unwrap_or(tail.len());
        let word = &tail[..end];
        let after = tail[end..].chars().next();
        let named = word == value || matches!(before, '.' | '#') || after == Some('(');
        if named && !site.table.named(word).is_empty() {
            found.strings.push(word.to_string());
        }
        rest = &tail[end..];
        before = ' ';
    }
}

pub fn of<'a>(project: &'a JavaProject, request: &'a Request, unit: &'a Unit, table: &'a Table) -> Found {
    let resolver = Resolver::new(&project.index, &unit.file, &unit.scope);
    let site = Site { project, unit, resolver, table, request_library: &request.library };
    let mut found = Found::default();
    walk(unit.file.tree.root_node(), |node| match node.kind() {
        "method_invocation" => invocation(&site, node, &mut found),
        "object_creation_expression" => creation(&site, node, &mut found),
        "method_reference" => reference(&site, node, &mut found),
        "string_literal" => string(&site, node, &mut found),
        _ => {}
    });
    found
}
