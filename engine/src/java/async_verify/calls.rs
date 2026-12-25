//! How the main sources call each method a test may verify: from work handed to another thread and not waited for,
//! or in any other way.
use crate::engine::source::{SourceFile, Up, children, walk};
use crate::java::Java;
use crate::java::fields::Fields;
use crate::java::helpers::{annotation_names, declarators};
use crate::java::types::model::Type;
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, Resolver};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

/// Text that shows an executor which runs its work on the calling thread.
pub const INLINE: [&str; 4] = ["SyncTaskExecutor", "Runnable::run", "irectExecutor", "CallerRunsPolicy"];

/// The executor types of the JDK and Spring; a type of the project may run its task itself.
const POOLS: [&str; 10] = [
    "java.util.concurrent.Executor",
    "java.util.concurrent.ExecutorService",
    "java.util.concurrent.ScheduledExecutorService",
    "java.util.concurrent.ThreadPoolExecutor",
    "java.util.concurrent.ForkJoinPool",
    "org.springframework.core.task.TaskExecutor",
    "org.springframework.core.task.AsyncTaskExecutor",
    "org.springframework.scheduling.TaskScheduler",
    "org.springframework.scheduling.concurrent.ThreadPoolTaskExecutor",
    "org.springframework.scheduling.concurrent.ThreadPoolTaskScheduler",
];

/// What an executor bean builds when it is known to run its work apart.
const BUILT: [&str; 6] = [
    "new ThreadPool",
    "new SimpleAsyncTaskExecutor",
    "new ForkJoinPool",
    "Executors.new",
    "ForkJoinPool.commonPool",
    "TaskExecutorBuilder",
];

/// Text of a method that may wait for the work it hands over, a pool closed by `try` included.
const JOINS: [&str; 9] = [
    "await",
    ".join()",
    ".get()",
    ".get(",
    "shutdown",
    "invokeAll",
    "close()",
    "countDown",
    "try (",
];

const STEREOTYPES: [&str; 5] = ["Service", "Component", "Repository", "Controller", "RestController"];

/// One place in the main sources that calls a method of the name.
pub struct Site {
    /// The class the call's receiver has, `None` when the sources do not tell.
    pub owner: Option<String>,
    pub apart: bool,
}

#[derive(Default)]
pub struct Sites {
    pub by_name: HashMap<String, Vec<Site>>,
    /// Whether an executor of the main sources may run its work on the calling thread.
    pub inline: bool,
}

fn annotated(file: &SourceFile, declaration: Node, simple: &str) -> bool {
    annotation_names(file, declaration)
        .iter()
        .any(|name| name.rsplit('.').next() == Some(simple))
}

/// Whether the call is a whole statement: nothing joins, chains or keeps what it returns.
fn dropped(call: Node) -> bool {
    call.up().is_some_and(|outer| outer.kind() == "expression_statement")
}

/// Whether the function object is given to something that runs it on another thread and drops the handle.
fn handed_over(resolver: &Resolver, function: Node) -> bool {
    let Some(call) = function
        .up()
        .filter(|list| list.kind() == "argument_list")
        .and_then(|list| list.up())
    else {
        return false;
    };
    let file = resolver.file;
    if call.kind() == "object_creation_expression" {
        let thread = call.field("type").is_some_and(|kind| file.text_of(kind) == "Thread");
        let started = call
            .up()
            .filter(|start| start.field("name").is_some_and(|name| file.text_of(name) == "start"));
        return thread && started.is_some_and(dropped);
    }
    let Some(name) = call.field("name").map(|name| file.text_of(name)) else {
        return false;
    };
    let Some(object) = call.field("object") else {
        return false;
    };
    match name {
        "runAsync" | "supplyAsync" => file.text_of(object) == "CompletableFuture" && dropped(call),
        "startVirtualThread" => file.text_of(object) == "Thread" && dropped(call),
        "execute" | "submit" | "schedule" => {
            let pool = resolver
                .type_of(object)
                .is_some_and(|kind| POOLS.contains(&kind.name().as_str()));
            pool && dropped(call)
        }
        _ => false,
    }
}

fn class_of(method: Node) -> Option<Node> {
    method
        .up()
        .filter(|body| body.kind() == "class_body")
        .and_then(|body| body.up())
}

/// The classes the main sources build with `new`, which no proxy stands before.
fn built_by_hand(files: &[SourceFile]) -> HashSet<String> {
    let mut found = HashSet::new();
    for file in files {
        walk(file.tree.root_node(), |node| {
            if node.kind() == "object_creation_expression"
                && let Some(made) = node.field("type")
            {
                let name = file.text_of(made).split('<').next().unwrap_or_default();
                found.insert(name.rsplit('.').next().unwrap_or(name).to_string());
            }
        });
    }
    found
}

/// A `void` `@Async` method of a bean class. Whether every call goes through the proxy is read at the call sites.
fn asynchronous(file: &SourceFile, method: Node, built: &HashSet<String>) -> bool {
    let void = method.field("type").is_some_and(|kind| file.text_of(kind) == "void");
    let bean = class_of(method).is_some_and(|class| STEREOTYPES.iter().any(|mark| annotated(file, class, mark)));
    let by_hand = class_of(method)
        .and_then(|class| class.field("name"))
        .is_some_and(|name| built.contains(file.text_of(name)));
    void && bean && !by_hand && annotated(file, method, "Async")
}

/// Whether the call sits in handed-over work: a function object a pool or a new thread runs, or an `@Async` method.
fn runs_apart(resolver: &Resolver, call: Node, main: &Main) -> bool {
    let mut at = call;
    let mut handed = false;
    while let Some(outer) = at.up() {
        match outer.kind() {
            "lambda_expression" => handed |= handed_over(resolver, outer),
            "method_declaration" => {
                let text = resolver.file.text_of(outer);
                let joined = JOINS.iter().any(|mark| text.contains(mark));
                let proxied = main.async_enabled && asynchronous(resolver.file, outer, &main.built);
                return !joined && (handed || proxied);
            }
            _ => {}
        }
        at = outer;
    }
    false
}

/// Whether the call of a method may skip the proxy of an `@Async` one: any receiver but a field of the class.
fn through_field(file: &SourceFile, object: Option<Node>) -> bool {
    let Some(object) = object else { return false };
    let name = file.text_of(object).trim_start_matches("this.");
    let mut field = false;
    walk(file.tree.root_node(), |node| {
        if node.kind() == "field_declaration" {
            field |= declarators(node)
                .iter()
                .any(|own| own.field("name").is_some_and(|own| file.text_of(own) == name));
        }
    });
    field
}

/// The methods of the main sources that are `@Async`, by name.
fn async_methods(files: &[SourceFile]) -> HashSet<String> {
    let mut found = HashSet::new();
    for file in files {
        walk(file.tree.root_node(), |node| {
            if node.kind() == "method_declaration"
                && annotated(file, node, "Async")
                && let Some(name) = node.field("name")
            {
                found.insert(file.text_of(name).to_string());
            }
        });
    }
    found
}

/// Whether the declaration makes an executor the rule cannot show to run apart.
fn own_executor(file: &SourceFile, node: Node) -> bool {
    match node.kind() {
        "class_declaration" => {
            let parents = ["superclass", "interfaces"]
                .iter()
                .filter_map(|field| node.field(field));
            parents
                .map(|parent| file.text_of(parent))
                .any(|text| text.contains("Executor"))
        }
        "method_declaration" => {
            let made = node
                .field("type")
                .is_some_and(|kind| file.text_of(kind).contains("Executor"));
            let text = file.text_of(node);
            let known =
                BUILT.iter().any(|built| text.contains(built)) && !INLINE.iter().any(|mark| text.contains(mark));
            made && annotated(file, node, "Bean") && !known
        }
        _ => false,
    }
}

/// `@EnableAsync` on a class that every profile and every setting loads.
fn enables_async(file: &SourceFile) -> bool {
    let mut enabled = false;
    walk(file.tree.root_node(), |node| {
        if node.kind() == "class_declaration" && annotated(file, node, "EnableAsync") {
            let marks = annotation_names(file, node);
            enabled |= !marks
                .iter()
                .any(|mark| mark.contains("Profile") || mark.contains("Conditional"));
        }
    });
    enabled
}

fn receiver_class(resolver: &Resolver, object: Node) -> Option<String> {
    match resolver.type_of(object)? {
        Type::Class(name, _) => Some(name),
        _ => None,
    }
}

struct Main<'a> {
    project: &'a JavaProject,
    async_enabled: bool,
    async_names: HashSet<String>,
    built: HashSet<String>,
}

fn read(main: &Main, file: &SourceFile, sites: &mut Sites) {
    let scope = FileScope::of(file);
    let resolver = Resolver::new(&main.project.index, file, &scope);
    let inline = INLINE.iter().any(|mark| file.text.contains(mark));
    walk(file.tree.root_node(), |node| {
        sites.inline |= own_executor(file, node);
        let (name, object, apart) = match node.kind() {
            "method_invocation" => {
                let Some(name) = node.field("name").map(|name| file.text_of(name)) else {
                    return;
                };
                let object = node.field("object");
                let lambda = std::iter::successors(node.up(), crate::engine::source::Up::up)
                    .any(|outer| outer.kind() == "lambda_expression" && handed_over(&resolver, outer));
                let proxied = !main.async_names.contains(name) || through_field(file, object);
                let apart = !inline && runs_apart(&resolver, node, main) && (lambda || proxied);
                (name, object, apart)
            }
            "method_reference" => {
                let parts = children(node);
                let (Some(object), Some(name)) = (parts.first(), parts.last()) else {
                    return;
                };
                (file.text_of(*name), Some(*object), false)
            }
            _ => return,
        };
        let owner = object.and_then(|object| receiver_class(&resolver, object));
        sites
            .by_name
            .entry(name.to_string())
            .or_default()
            .push(Site { owner, apart });
    });
}

/// The `@Async` methods that some call may reach without the proxy: those are no handover at all.
fn unproxied(files: &[SourceFile], names: &HashSet<String>) -> bool {
    files.iter().any(|file| {
        let mut skips = false;
        walk(file.tree.root_node(), |node| {
            let (name, object) = match node.kind() {
                "method_invocation" => (node.field("name"), node.field("object")),
                "method_reference" => (children(node).last().copied(), None),
                _ => return,
            };
            let named = name.is_some_and(|name| names.contains(file.text_of(name)));
            skips |= named && !through_field(file, object);
        });
        skips
    })
}

/// Every call of the files of the run that `is_test` does not claim.
pub fn sites(project: &JavaProject, is_test: &dyn Fn(&str) -> bool) -> Sites {
    let mut paths: Vec<&String> = project.sources.values().filter(|path| !is_test(path)).collect();
    paths.sort();
    paths.dedup();
    let files: Vec<SourceFile> = paths
        .iter()
        .filter_map(|path| crate::engine::runner::parse(&(*path).into(), &Java))
        .collect();
    let async_names = async_methods(&files);
    let async_enabled = files.iter().any(enables_async) && !unproxied(&files, &async_names);
    let built = built_by_hand(&files);
    let main = Main {
        project,
        async_enabled,
        async_names,
        built,
    };
    let mut found = Sites::default();
    for file in &files {
        read(&main, file, &mut found);
    }
    found
}
