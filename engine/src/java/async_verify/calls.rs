//! How the main sources call each method a test may verify: from work handed to another thread and not waited for,
//! or in any other way.
use crate::engine::source::{SourceFile, Up, children, walk};
use crate::java::Java;
use crate::java::fields::Fields;
use crate::java::helpers::annotation_names;
use crate::java::types::model::Type;
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, Resolver};
use std::collections::HashMap;
use tree_sitter::Node;

/// Text that shows an executor which runs its work on the calling thread.
const INLINE: [&str; 4] = ["SyncTaskExecutor", "Runnable::run", "directExecutor", "CallerRunsPolicy"];

/// One place in the main sources that calls a method of the name.
pub struct Site {
    /// The class the call's receiver has, `None` when the sources do not tell.
    pub owner: Option<String>,
    pub apart: bool,
}

#[derive(Default)]
pub struct Sites {
    pub by_name: HashMap<String, Vec<Site>>,
    /// Whether a bean of the main sources may be an executor that runs on the calling thread.
    pub inline: bool,
}

fn annotated(file: &SourceFile, declaration: Node, simple: &str) -> bool {
    annotation_names(file, declaration).iter().any(|name| name.rsplit('.').next() == Some(simple))
}

/// Whether the call is a whole statement: nothing joins, chains or keeps what it returns.
fn dropped(call: Node) -> bool {
    call.up().is_some_and(|outer| outer.kind() == "expression_statement")
}

/// Whether the function object is given to something that runs it on another thread and drops the handle.
fn handed_over(resolver: &Resolver, function: Node) -> bool {
    let Some(call) = function.up().filter(|list| list.kind() == "argument_list").and_then(|list| list.up()) else {
        return false;
    };
    let file = resolver.file;
    if call.kind() == "object_creation_expression" {
        let thread = call.field("type").is_some_and(|kind| file.text_of(kind) == "Thread");
        let started = call.up().filter(|start| start.field("name").is_some_and(|name| file.text_of(name) == "start"));
        return thread && started.is_some_and(dropped);
    }
    let Some(name) = call.field("name").map(|name| file.text_of(name)) else { return false };
    let Some(object) = call.field("object") else { return false };
    match name {
        "runAsync" | "supplyAsync" => file.text_of(object) == "CompletableFuture" && dropped(call),
        "startVirtualThread" => file.text_of(object) == "Thread" && dropped(call),
        "execute" | "submit" | "schedule" => {
            let kind = resolver.type_of(object);
            let pool = kind.is_some_and(|kind| {
                let name = kind.name();
                ["Executor", "ExecutorService", "TaskExecutor", "TaskScheduler"].iter().any(|end| name.ends_with(end))
            });
            pool && dropped(call)
        }
        _ => false,
    }
}

/// An `@Async` method that returns nothing and that its own file never names, so every call goes through the proxy.
fn asynchronous(file: &SourceFile, method: Node) -> bool {
    let void = method.field("type").is_some_and(|kind| file.text_of(kind) == "void");
    let Some(name) = method.field("name").map(|name| file.text_of(name)) else { return false };
    let mut named_here = false;
    walk(file.tree.root_node(), |node| {
        let called = node.kind() == "method_invocation"
            && node.field("name").is_some_and(|own| file.text_of(own) == name)
            && node.field("object").is_none_or(|object| object.kind() == "this");
        named_here |= called;
    });
    void && !named_here && annotated(file, method, "Async")
}

fn runs_apart(resolver: &Resolver, call: Node, async_enabled: bool) -> bool {
    let mut at = call;
    while let Some(outer) = at.up() {
        match outer.kind() {
            "lambda_expression" if handed_over(resolver, outer) => return true,
            "method_declaration" => return async_enabled && asynchronous(resolver.file, outer),
            _ => at = outer,
        }
    }
    false
}

fn receiver_class(resolver: &Resolver, object: Node) -> Option<String> {
    match resolver.type_of(object)? {
        Type::Class(name, _) => Some(name),
        _ => None,
    }
}

fn read(project: &JavaProject, file: &SourceFile, async_enabled: bool, sites: &mut Sites) {
    let inline = INLINE.iter().any(|mark| file.text.contains(mark));
    sites.inline |= inline && file.text.contains("@Bean");
    let scope = FileScope::of(file);
    let resolver = Resolver::new(&project.index, file, &scope);
    walk(file.tree.root_node(), |node| {
        let (name, object, apart) = match node.kind() {
            "method_invocation" => {
                let Some(name) = node.field("name") else { return };
                let apart = !inline && runs_apart(&resolver, node, async_enabled);
                (file.text_of(name), node.field("object"), apart)
            }
            "method_reference" => {
                let parts = children(node);
                let (Some(object), Some(name)) = (parts.first(), parts.last()) else { return };
                (file.text_of(*name), Some(*object), false)
            }
            _ => return,
        };
        let owner = object.and_then(|object| receiver_class(&resolver, object));
        sites.by_name.entry(name.to_string()).or_default().push(Site { owner, apart });
    });
}

/// Every call of the files of the run that `is_test` does not claim.
pub fn sites(project: &JavaProject, is_test: &dyn Fn(&str) -> bool) -> Sites {
    let mut paths: Vec<&String> = project.sources.values().filter(|path| !is_test(path)).collect();
    paths.sort();
    paths.dedup();
    let files: Vec<SourceFile> =
        paths.iter().filter_map(|path| crate::engine::runner::parse(&(*path).into(), &Java)).collect();
    let async_enabled = files.iter().any(|file| file.text.contains("EnableAsync"));
    let mut found = Sites::default();
    for file in &files {
        read(project, file, async_enabled, &mut found);
    }
    found
}
