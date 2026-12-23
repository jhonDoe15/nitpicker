use super::declared::Table;
use super::sites::Found;
use super::{Request, Unit};
use crate::context::calls::Facts;
use crate::java::helpers::has_modifier;
use crate::java::types::index::simple_name;
use crate::java::types::model::ClassInfo;
use crate::java::types::project::JavaProject;
use crate::java::types::scope::Resolver;
use std::collections::HashMap;
use tree_sitter::Node;

const HARMLESS: &[&str] = &[
    "Beta",
    "CanIgnoreReturnValue",
    "CheckForNull",
    "CheckReturnValue",
    "Contract",
    "Deprecated",
    "FunctionalInterface",
    "Generated",
    "Immutable",
    "NonNull",
    "Nonnull",
    "NotNull",
    "NotThreadSafe",
    "Nullable",
    "Pure",
    "SafeVarargs",
    "SuppressWarnings",
    "ThreadSafe",
    "VisibleForTesting",
];
const SERIALIZATION: &[&str] = &["writeObject", "readObject", "readObjectNoData", "writeReplace", "readResolve"];
const OF_OBJECT: &[(&str, usize)] = &[("equals", 1), ("hashCode", 0), ("toString", 0), ("clone", 0), ("finalize", 0)];

pub type Subclasses = HashMap<String, Vec<String>>;

pub fn subclasses(project: &JavaProject) -> Subclasses {
    let mut found = Subclasses::new();
    for class in project.sources.keys() {
        for ancestor in project.index.lineage(class).iter().filter(|ancestor| *ancestor != class) {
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

fn declares(project: &JavaProject, class: &str, method: &Method) -> bool {
    project.index.get(class).is_some_and(|info| {
        info.methods.iter().any(|other| {
            other.name == method.name
                && other.parameters.len() == method.parameters
                && !other.is_private
                && !other.is_static
        })
    })
}

fn dispatch(project: &JavaProject, subclasses: &Subclasses, method: &Method) -> Option<&'static str> {
    if has_modifier(method.node, "static") || has_modifier(method.node, "private") {
        return None;
    }
    let class = &method.info.name;
    let lineage = project.index.lineage(class);
    let inherited = lineage.iter().filter(|ancestor| *ancestor != class);
    if OF_OBJECT.contains(&(method.name, method.parameters))
        || inherited.into_iter().any(|ancestor| declares(project, ancestor, method))
    {
        return Some("overrides");
    }
    let below = || subclasses.get(class).into_iter().flatten();
    if below().any(|sub| declares(project, sub, method)) {
        return Some("overridden");
    }
    for sub in below() {
        let mixed = project.index.lineage(sub);
        let other = mixed.iter().filter(|ancestor| *ancestor != sub && !lineage.contains(ancestor));
        if other.into_iter().any(|ancestor| declares(project, ancestor, method)) {
            return Some("overrides");
        }
    }
    (!project.index.complete(class)).then_some("unknown supertype")
}

fn unfamiliar(resolver: &Resolver, declaration: Node) -> bool {
    resolver.annotation_names(declaration).iter().any(|name| {
        let simple = simple_name(name);
        !HARMLESS.contains(&simple) && simple != "Override"
    })
}

fn accessor(method: &Method) -> bool {
    let after =
        |prefix: &str| method.name.strip_prefix(prefix).is_some_and(|rest| rest.starts_with(char::is_uppercase));
    has_modifier(method.node, "public")
        && !has_modifier(method.node, "static")
        && (((after("get") || after("is")) && method.parameters == 0) || (after("set") && method.parameters == 1))
}

pub fn declaration(
    project: &JavaProject,
    request: &Request,
    unit: &Unit,
    resolver: &Resolver,
    subclasses: &Subclasses,
    method: &Method,
) -> Option<&'static str> {
    let node = method.node;
    let private = has_modifier(node, "private");
    if let Some(reason) = dispatch(project, subclasses, method) {
        return Some(reason);
    }
    if resolver.annotation_names(node).iter().any(|name| name.ends_with("Override")) {
        return Some("overrides");
    }
    if unfamiliar(resolver, node) {
        return Some("annotated");
    }
    if request.published.contains(&unit.relative) && visible(node, method.info.is_interface) {
        return Some("published");
    }
    let mut enclosing = Vec::new();
    let mut current = Some(node);
    while let Some(at) = current {
        enclosing.push(at);
        current = crate::engine::source::parent(at);
    }
    let framework = enclosing.iter().skip(1).any(|at| at.kind().ends_with("_declaration") && unfamiliar(resolver, *at));
    let launched = method.name == "main" && has_modifier(node, "static");
    let tested = method.name.starts_with("test")
        && project.index.lineage(&method.info.name).iter().any(|ancestor| ancestor == "junit.framework.TestCase");
    let serialized = private && SERIALIZATION.contains(&method.name);
    if request.entries.contains(&unit.relative) || launched || tested || serialized || (framework && !private) {
        return Some("called by a framework or tool");
    }
    accessor(method).then_some("bean accessor")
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
    for (at, declared) in table.list.into_iter().enumerate() {
        let mut function = declared.function;
        let name = declared.method.as_str();
        if function.asynchronous {
            function.calls.iter_mut().for_each(|call| call.catch = None);
        }
        let other = named.get(name).or_else(|| mentioned.get(name)).copied().or(refused[at]);
        function.incomplete = function.incomplete.or_else(|| other.map(String::from));
        if function.incomplete.is_none() && !function.calls.is_empty() && function.calls.iter().all(|call| call.test) {
            function.incomplete = Some("only tests call it".to_string());
        }
        functions.push(function);
    }
    Facts { functions, library }
}
