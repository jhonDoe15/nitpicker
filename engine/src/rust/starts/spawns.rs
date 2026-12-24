//! Which calls spawn, by the path the crate model places them at.
use crate::engine::source::{SourceFile, ancestor, walk};
use crate::rust::crates::Model;
use tree_sitter::Node;

/// Spawning functions that return a handle, and how they run the work.
const WITH_HANDLE: &[(&str, &str)] = &[
    ("tokio::spawn", "task"),
    ("tokio::task::spawn", "task"),
    ("tokio::task::spawn_local", "task"),
    ("tokio::task::spawn_blocking", "blocking"),
    ("tokio::runtime::Handle::spawn", "task"),
    ("tokio::runtime::Handle::spawn_blocking", "blocking"),
    ("std::thread::spawn", "thread"),
    ("std::thread::Builder::spawn", "thread"),
    ("async_std::task::spawn", "task"),
    ("async_std::task::spawn_blocking", "blocking"),
    ("actix_web::rt::spawn", "task"),
    ("actix_rt::spawn", "task"),
    ("actix_rt::task::spawn_blocking", "blocking"),
    ("actix_web::rt::task::spawn_blocking", "blocking"),
];

/// Spawning functions that give no handle back, so the work is always left running.
const WITHOUT_HANDLE: &[(&str, &str)] = &[
    ("rayon::spawn", "pool"),
    ("rayon::spawn_fifo", "pool"),
    ("wasm_bindgen_futures::spawn_local", "task"),
];

/// The calls whose result is a value `spawn` can be called on, and the type it stands for.
const MAKERS: &[(&str, &str)] = &[
    ("std::thread::Builder::new", "std::thread::Builder"),
    ("tokio::runtime::Handle::current", "tokio::runtime::Handle"),
    ("tokio::runtime::Runtime::new", "tokio::runtime::Handle"),
    ("tokio::runtime::Builder::new_current_thread", "tokio::runtime::Handle"),
    ("tokio::runtime::Builder::new_multi_thread", "tokio::runtime::Handle"),
];

pub struct Spawn {
    pub via: &'static str,
    pub handle: bool,
}

/// The path a call names. A glob import of a crate this engine cannot read leaves every path unplaced, so a path
/// written from its crate is taken as written then.
fn called<'f>(file: &SourceFile, model: &Model<'f>, call: Node<'f>) -> Option<String> {
    let written = || {
        Some(
            file.text_of(call.child_by_field_name("function")?)
                .trim_start_matches("::")
                .to_string(),
        )
    };
    model.resolve(call).or_else(written)
}

/// The type of the value a method is called on, when a maker in the chain or in its `let` says.
fn made_by<'f>(file: &SourceFile, model: &Model<'f>, value: Node<'f>, depth: usize) -> Option<&'static str> {
    match value.kind() {
        "try_expression" => made_by(file, model, value.named_child(0)?, depth),
        "call_expression" => {
            let function = value.child_by_field_name("function")?;
            if function.kind() == "field_expression" {
                return made_by(file, model, function.child_by_field_name("value")?, depth);
            }
            let path = called(file, model, value)?;
            MAKERS.iter().find(|(maker, _)| *maker == path).map(|(_, made)| *made)
        }
        "identifier" if depth == 0 => {
            let body = ancestor(value, &["function_item"])?;
            let name = file.text_of(value);
            let mut bound = None;
            walk(body, |node| {
                let named = node
                    .child_by_field_name("pattern")
                    .is_some_and(|found| file.text_of(found) == name);
                if node.kind() == "let_declaration" && named && node.start_byte() < value.start_byte() {
                    bound = node.child_by_field_name("value");
                }
            });
            made_by(file, model, bound?, depth + 1)
        }
        _ => None,
    }
}

fn method_path<'f>(file: &SourceFile, model: &Model<'f>, function: Node<'f>) -> Option<String> {
    let name = file.text_of(function.child_by_field_name("field")?);
    if !matches!(name, "spawn" | "spawn_blocking") {
        return None;
    }
    let made = made_by(file, model, function.child_by_field_name("value")?, 0)?;
    Some(format!("{made}::{name}"))
}

pub fn spawn<'f>(file: &SourceFile, model: &Model<'f>, call: Node<'f>) -> Option<Spawn> {
    let function = call.child_by_field_name("function")?;
    let path = match function.kind() {
        "field_expression" => method_path(file, model, function)?,
        _ => called(file, model, call)?,
    };
    let found = |table: &[(&str, &'static str)]| table.iter().find(|(name, _)| *name == path).map(|(_, via)| *via);
    let with = found(WITH_HANDLE).map(|via| Spawn { via, handle: true });
    with.or_else(|| found(WITHOUT_HANDLE).map(|via| Spawn { via, handle: false }))
}
