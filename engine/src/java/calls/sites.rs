use super::declared::{Declared, Table};
use super::{Request, Unit, uses, values};
use crate::context::calls::{Call, LibraryCall};
use crate::engine::nodes::sitter::code_children;
use crate::engine::source::{ParentTable, walk};
use crate::java::fields::Fields;
use crate::java::types::expr::{self, Receiver};
use crate::java::types::model::Type;
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{Resolver, enclosing_types};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use tree_sitter::Node;

type Question = (String, Option<usize>, Option<Vec<String>>, &'static str);

#[derive(Default)]
pub struct Found {
    pub calls: Vec<(usize, Call)>,
    pub refused: Vec<(usize, &'static str)>,
    pub strings: Vec<String>,
    pub library: Vec<LibraryCall>,
    asked: HashSet<Question>,
}

type Identifiers<'a> = HashMap<&'a str, Vec<Node<'a>>>;

pub struct Site<'a> {
    pub project: &'a JavaProject,
    pub unit: &'a Unit,
    pub resolver: Resolver<'a>,
    pub table: &'a Table,
    pub request_library: &'a [String],
    identifiers: RefCell<HashMap<usize, Rc<Identifiers<'a>>>>,
}

impl<'a> Site<'a> {
    pub fn identifiers(&self, scope: Node, name: &str) -> Vec<Node<'a>> {
        let known = self.identifiers.borrow().get(&scope.id()).cloned();
        let found = known.unwrap_or_else(|| {
            let mut found = Identifiers::new();
            let root: Node<'a> = self.unit.file.tree.root_node();
            let within = root
                .descendant_for_byte_range(scope.start_byte(), scope.end_byte())
                .unwrap_or(root);
            walk(within, |node| {
                if node.kind() == "identifier" {
                    found.entry(self.unit.file.text_of(node)).or_default().push(node);
                }
            });
            let found = Rc::new(found);
            self.identifiers.borrow_mut().insert(scope.id(), found.clone());
            found
        });
        found.get(name).cloned().unwrap_or_default()
    }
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
    let class = enclosing_types(&site.unit.scope, node)
        .into_iter()
        .next()
        .unwrap_or_default();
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
        apart: false,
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
        Receiver::Value(_) => None,
    }
}

/// The methods a use may mean when it does not say which: by name, number of arguments and the types it may be on.
struct Meant<'a> {
    name: &'a str,
    count: Option<usize>,
    owners: Option<Vec<String>>,
}

impl Meant<'_> {
    fn refuse(self, site: &Site, found: &mut Found, reason: &'static str) {
        let named = site.table.named(self.name);
        let question = (self.name.to_string(), self.count, self.owners.clone(), reason);
        if named.is_empty() || !found.asked.insert(question) {
            return;
        }
        let possible = named
            .iter()
            .copied()
            .filter(|at| self.fits(site, &site.table.list[*at]));
        found.refused.extend(possible.map(|at| (at, reason)));
    }

    fn fits(&self, site: &Site, declared: &Declared) -> bool {
        let arity = self.count.is_none_or(|count| {
            declared.erased.len() == count || (declared.varargs && count + 1 >= declared.erased.len())
        });
        let owned = |owners: &Vec<String>| owners.iter().any(|owner| related(site, owner, &declared.class));
        arity && self.owners.as_ref().is_none_or(owned)
    }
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
    let member = if constructs {
        class.to_string()
    } else {
        format!("{class}.{}", resolved.method.name)
    };
    listed.then(|| LibraryCall {
        package,
        member,
        constructs,
        call: call(),
    })
}

fn invocation(site: &Site, node: Node, found: &mut Found) {
    let (Some(name), Some(arguments)) = (node.field("name"), node.field("arguments")) else {
        return;
    };
    let name = site.unit.file.text_of(name);
    let Some(resolved) = site.resolver.resolve_call(node) else {
        let meant = Meant {
            name,
            count: Some(code_children(arguments).len()),
            owners: owners(site, node.field("object"), node),
        };
        meant.refuse(site, found, "a call to it does not resolve");
        return;
    };
    let erased: Vec<String> = resolved.method.parameters.iter().map(Type::name).collect();
    match site.table.find(&resolved.declaring, &resolved.method.name, &erased) {
        Some(at) => found.calls.push((at, record(site, node, arguments))),
        None => found
            .library
            .extend(library(site, &resolved, false, || record(site, node, arguments))),
    }
}

fn creation(site: &Site, node: Node, found: &mut Found) {
    let Some(arguments) = node.field("arguments") else {
        return;
    };
    let Some(resolved) = site.resolver.resolve_constructor(node) else {
        return;
    };
    found
        .library
        .extend(library(site, &resolved, true, || record(site, node, arguments)));
}

fn reference(site: &Site, node: Node, found: &mut Found) {
    let Some(last) = crate::engine::source::children(node).last().copied() else {
        return;
    };
    let name = site.unit.file.text_of(last);
    let owners = site.resolver.reference_owner(node).and_then(|(owner, _)| match owner {
        Type::Class(owner, _) => Some(vec![owner]),
        _ => None,
    });
    let meant = Meant {
        name,
        count: None,
        owners,
    };
    meant.refuse(site, found, "used as a value");
}

fn record_pattern(site: &Site, node: Node, found: &mut Found) {
    let Some(written) = crate::engine::source::named_children(node).into_iter().next() else {
        return;
    };
    let text = site.unit.file.text_of(written);
    let bare = text.split('<').next().unwrap_or_default();
    let Some(class) = site.resolver.class_name(written, bare) else {
        return;
    };
    let components = site.table.of_class(&class).iter().copied();
    let accessors = components.filter(|at| site.table.list[*at].erased.is_empty());
    found
        .refused
        .extend(accessors.map(|at| (at, "used by a record pattern")));
}

fn string(site: &Site, node: Node, found: &mut Found) {
    let Some(value) = expr::literal_text(&site.unit.file, node) else {
        return;
    };
    let mut rest = value.as_str();
    let mut before = ' ';
    while let Some(start) = rest.find(|letter: char| letter.is_alphanumeric() || letter == '_') {
        before = rest[..start].chars().last().unwrap_or(before);
        let tail = &rest[start..];
        let end = tail
            .find(|letter: char| !(letter.is_alphanumeric() || letter == '_'))
            .unwrap_or(tail.len());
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
    let _parents = ParentTable::of(unit.file.tree.root_node());
    let identifiers = RefCell::default();
    let site = Site {
        project,
        unit,
        resolver,
        table,
        request_library: &request.library,
        identifiers,
    };
    let mut found = Found::default();
    walk(unit.file.tree.root_node(), |node| match node.kind() {
        "method_invocation" => invocation(&site, node, &mut found),
        "object_creation_expression" => creation(&site, node, &mut found),
        "method_reference" => reference(&site, node, &mut found),
        "record_pattern" => record_pattern(&site, node, &mut found),
        "string_literal" => string(&site, node, &mut found),
        _ => {}
    });
    found
}
