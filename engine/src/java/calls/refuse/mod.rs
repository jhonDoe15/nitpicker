mod family;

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
use std::collections::HashMap;
use tree_sitter::Node;

const HARMLESS: &[&str] = &[
    "Async",
    "Beta",
    "CacheEvict",
    "CachePut",
    "Cacheable",
    "Caching",
    "CanIgnoreReturnValue",
    "CheckForNull",
    "CheckReturnValue",
    "Contract",
    "Deprecated",
    "FunctionalInterface",
    "Generated",
    "Immutable",
    "Modifying",
    "NonNull",
    "Nonnull",
    "NotNull",
    "NotThreadSafe",
    "Nullable",
    "PostAuthorize",
    "PreAuthorize",
    "Pure",
    "Query",
    "Retryable",
    "SafeVarargs",
    "SuppressWarnings",
    "ThreadSafe",
    "Transactional",
    "VisibleForTesting",
];
const STEREOTYPES: &[&str] = &[
    "AllArgsConstructor",
    "Component",
    "ConditionalOnMissingBean",
    "ConditionalOnProperty",
    "Configuration",
    "Controller",
    "ControllerAdvice",
    "Data",
    "DependsOn",
    "DependsOnDatabaseInitialization",
    "Embeddable",
    "Entity",
    "Getter",
    "Lazy",
    "MappedSuperclass",
    "Mapper",
    "NoArgsConstructor",
    "Order",
    "Primary",
    "Profile",
    "Qualifier",
    "Repository",
    "RequestMapping",
    "RequiredArgsConstructor",
    "RestController",
    "RestControllerAdvice",
    "Scope",
    "Service",
    "Setter",
    "Slf4j",
    "Table",
    "Transactional",
    "Validated",
    "Value",
    "XmlRootElement",
];
const CLOSERS: &[&str] = &["close", "shutdown"];
const SERIALIZATION: &[&str] = &[
    "writeObject",
    "readObject",
    "readObjectNoData",
    "writeReplace",
    "readResolve",
];
const OF_OBJECT: &[(&str, usize)] = &[
    ("equals", 1),
    ("hashCode", 0),
    ("toString", 0),
    ("clone", 0),
    ("finalize", 0),
];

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

const PERSISTED: &[&str] = &["Embeddable", "Entity", "MappedSuperclass"];
const MARSHAL_CALLBACKS: &[&str] = &["afterMarshal", "afterUnmarshal", "beforeMarshal", "beforeUnmarshal"];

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
    let marked = resolver
        .annotation_names(node)
        .iter()
        .any(|name| name.ends_with("Override"));
    if marked && !overriding(project, method) {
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
    let types = || {
        enclosing
            .iter()
            .skip(1)
            .filter(|at| at.kind().ends_with("_declaration"))
    };
    let closer = method.parameters == 0 && CLOSERS.contains(&method.name);
    let framework = types().any(|at| calling(resolver, *at) || (closer && annotated(resolver, *at, STEREOTYPES)));
    let written = node.child_by_field_name("body").is_some() && !private;
    let generated = written && types().any(|at| annotated(resolver, *at, &["Mapper"]));
    let called_back = MARSHAL_CALLBACKS.contains(&method.name);
    let persisted = types().any(|at| annotated(resolver, *at, PERSISTED));
    let launched = method.name == "main" && has_modifier(node, "static");
    let tested = method.name.starts_with("test")
        && project
            .index
            .lineage(&method.info.name)
            .iter()
            .any(|ancestor| ancestor == "junit.framework.TestCase");
    let serialized = private && SERIALIZATION.contains(&method.name);
    if request.entries.contains(&unit.relative)
        || launched
        || tested
        || serialized
        || called_back
        || generated
        || (framework && !private)
    {
        return Some("called by a framework or tool");
    }
    accessor(method, persisted).then_some("bean accessor")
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
