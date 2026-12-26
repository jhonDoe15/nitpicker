mod family;
mod names;

pub use family::{Families, families};

use super::declared::Table;
use super::sites::Found;
use super::{Request, Unit};
use crate::context::calls::{Facts, Function};
use crate::java::helpers::has_modifier;
use crate::java::types::index::simple_name;
use crate::java::types::model::ClassInfo;
use crate::java::types::project::JavaProject;
use crate::java::types::scope::Resolver;
use names::{CLOSERS, HARMLESS, MARSHAL_CALLBACKS, OF_OBJECT, PERSISTED, SERIALIZATION, STEREOTYPES};
use std::collections::HashMap;
use tree_sitter::Node;

pub type Subclasses = HashMap<String, Vec<String>>;

pub fn subclasses(project: &JavaProject) -> Subclasses {
    let mut found = Subclasses::new();
    for class in project.sources.keys() {
        for ancestor in project
            .index
            .lineage(class)
            .iter()
            .filter(|ancestor| *ancestor != class)
        {
            found.entry(ancestor.clone()).or_default().push(class.clone());
        }
    }
    found
}

pub struct Method<'a, 't> {
    pub node: Node<'t>,
    pub info: &'a ClassInfo,
    pub name: &'a str,
    pub parameters: usize,
}

pub fn visible(node: Node, interface: bool) -> bool {
    has_modifier(node, "public") || has_modifier(node, "protected") || (interface && !has_modifier(node, "private"))
}

fn declares(project: &JavaProject, class: &str, name: &str, parameters: usize) -> bool {
    project.index.get(class).is_some_and(|info| {
        info.methods.iter().any(|other| {
            other.name == name && other.parameters.len() == parameters && !other.is_private && !other.is_static
        })
    })
}

fn library<'a>(project: &JavaProject, mut classes: impl Iterator<Item = &'a String>, method: &Method) -> bool {
    classes.any(|class| {
        let outside = !project.sources.contains_key(class.as_str());
        outside && declares(project, class, method.name, method.parameters)
    })
}

fn dispatch(project: &JavaProject, subclasses: &Subclasses, method: &Method) -> Option<&'static str> {
    if has_modifier(method.node, "static") || has_modifier(method.node, "private") {
        return None;
    }
    let class = &method.info.name;
    let lineage = project.index.lineage(class);
    let inherited = lineage.iter().filter(|ancestor| *ancestor != class);
    if OF_OBJECT.contains(&(method.name, method.parameters)) || library(project, inherited, method) {
        return Some("overrides");
    }
    for sub in subclasses.get(class).into_iter().flatten() {
        let mixed = project.index.lineage(sub);
        let other = mixed
            .iter()
            .filter(|ancestor| *ancestor != sub && !lineage.contains(ancestor));
        if library(project, other, method) {
            return Some("overrides");
        }
    }
    (!project.index.complete(class)).then_some("unknown supertype")
}

fn overriding(project: &JavaProject, method: &Method) -> bool {
    let class = &method.info.name;
    let lineage = project.index.lineage(class);
    lineage
        .iter()
        .any(|ancestor| ancestor != class && declares(project, ancestor, method.name, method.parameters))
}

fn unfamiliar(resolver: &Resolver, declaration: Node) -> bool {
    resolver.annotation_names(declaration).iter().any(|name| {
        let simple = simple_name(name);
        !HARMLESS.contains(&simple) && simple != "Override"
    })
}

fn calling(resolver: &Resolver, declaration: Node) -> bool {
    resolver.annotation_names(declaration).iter().any(|name| {
        let simple = simple_name(name);
        !HARMLESS.contains(&simple) && !STEREOTYPES.contains(&simple)
    })
}

fn annotated(resolver: &Resolver, declaration: Node, names: &[&str]) -> bool {
    resolver
        .annotation_names(declaration)
        .iter()
        .any(|name| names.contains(&simple_name(name)))
}

fn accessor(method: &Method, persisted: bool) -> bool {
    let after = |prefix: &str| {
        method
            .name
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with(char::is_uppercase))
    };
    (persisted || has_modifier(method.node, "public"))
        && !has_modifier(method.node, "static")
        && (((after("get") || after("is")) && method.parameters == 0) || (after("set") && method.parameters == 1))
}

/// A method and what it takes to tell whether calls to it can be missed.
pub struct Declaration<'a, 't> {
    pub project: &'a JavaProject,
    pub request: &'a Request<'a>,
    pub unit: &'a Unit,
    pub resolver: &'a Resolver<'a>,
    pub subclasses: &'a Subclasses,
    pub method: &'a Method<'a, 't>,
}

impl Declaration<'_, '_> {
    pub fn reason(&self) -> Option<&'static str> {
        let Declaration { project, method, .. } = self;
        let node = method.node;
        if let Some(reason) = dispatch(project, self.subclasses, method) {
            return Some(reason);
        }
        if annotated_override(self.resolver, node) && !overriding(project, method) {
            return Some("overrides");
        }
        if unfamiliar(self.resolver, node) {
            return Some("annotated");
        }
        if self.request.published.contains(&self.unit.relative) && visible(node, method.info.is_interface) {
            return Some("published");
        }
        if self.request.entries.contains(&self.unit.relative) || self.named_entry() || self.called_through_type() {
            return Some("called by a framework or tool");
        }
        accessor(method, self.within(PERSISTED)).then_some("bean accessor")
    }

    /// Whether a tool calls the method by its name.
    fn named_entry(&self) -> bool {
        let Method { node, info, name, .. } = *self.method;
        let tested = || {
            let lineage = self.project.index.lineage(&info.name);
            lineage.iter().any(|ancestor| ancestor == "junit.framework.TestCase")
        };
        MARSHAL_CALLBACKS.contains(&name)
            || (name == "main" && has_modifier(node, "static"))
            || (SERIALIZATION.contains(&name) && has_modifier(node, "private"))
            || (name.starts_with("test") && tested())
    }

    /// Whether an annotation on a type around it says that a framework calls the method.
    fn called_through_type(&self) -> bool {
        let Method {
            node, name, parameters, ..
        } = *self.method;
        if has_modifier(node, "private") {
            return false;
        }
        let closer = parameters == 0 && CLOSERS.contains(&name);
        let written = node.child_by_field_name("body").is_some();
        types_around(node).any(|at| calling(self.resolver, at))
            || (closer && self.within(STEREOTYPES))
            || (written && self.within(&["Mapper"]))
    }

    fn within(&self, names: &[&str]) -> bool {
        types_around(self.method.node).any(|at| annotated(self.resolver, at, names))
    }
}

fn types_around(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    std::iter::successors(crate::engine::source::parent(node), |at| {
        crate::engine::source::parent(*at)
    })
    .filter(|at| at.kind().ends_with("_declaration"))
}

fn annotated_override(resolver: &Resolver, node: Node) -> bool {
    let names = resolver.annotation_names(node);
    names.iter().any(|name| name.ends_with("Override"))
}

pub fn link(mut table: Table, found: Vec<Found>, mentioned: &HashMap<&str, &'static str>) -> Facts {
    let mut library = Vec::new();
    let mut refused: Vec<Option<&'static str>> = vec![None; table.list.len()];
    let mut named: HashMap<String, &'static str> = HashMap::new();
    for one in found {
        library.extend(one.library);
        for (at, call) in one.calls {
            table.list[at].function.calls.push(call);
        }
        for (at, reason) in one.refused {
            refused[at] = Some(refused[at].map_or(reason, |known| known.min(reason)));
        }
        named.extend(one.strings.into_iter().map(|name| (name, "named in a string")));
    }
    let mut functions = Vec::new();
    for (at, declared) in std::mem::take(&mut table.list).into_iter().enumerate() {
        let mut function = declared.function;
        let name = declared.method.as_str();
        if function.asynchronous {
            function.calls.iter_mut().for_each(|call| call.catch = None);
        }
        let other = named.get(name).or_else(|| mentioned.get(name)).copied().or(refused[at]);
        function.incomplete = function.incomplete.or_else(|| other.map(String::from));
        functions.push(function);
    }
    table.families.join(&mut functions);
    let tests_only = |function: &&mut Function| {
        let called = !function.calls.is_empty() && function.calls.iter().all(|call| call.test);
        function.incomplete.is_none() && called
    };
    for function in functions.iter_mut().filter(tests_only) {
        function.incomplete = Some("only tests call it".to_string());
    }
    Facts { functions, library }
}
