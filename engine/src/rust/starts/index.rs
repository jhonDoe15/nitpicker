//! The project's functions by the path the crate model gives them, and what each one does while it runs: its own
//! spawns and its calls of other functions of the project.
use super::Start;
use super::handles::{Fate, fate};
use super::spawns::spawn;
use crate::engine::source::{SourceFile, ancestor, named_children, parent};
use crate::rust::crates::{Model, module_name, plain_name};
use std::path::Path;
use tree_sitter::Node;

/// Methods that run the closure they are given before they return.
const RUNNING: &[&str] = &["all", "and_then", "any", "for_each", "map_err", "retain"];
/// Functions that run the closure they are given before they return.
const SCOPES: &[&str] = &["std::thread::scope", "rayon::scope"];
const SELF_TYPE: &str = "Self::";

pub struct Function {
    pub path: String,
    pub asynchronous: bool,
    pub calls: Vec<Call>,
}

/// One call of a file: what it spawns itself, and the function of the project it names.
pub struct Call {
    pub line: usize,
    pub column: usize,
    pub label: String,
    pub direct: Option<Start>,
    pub target: Option<String>,
    pub awaited: bool,
}

pub struct File {
    pub functions: Vec<Function>,
    /// Every call with a spawn or a target, in a function or not.
    pub calls: Vec<Call>,
}

struct Reader<'f> {
    file: &'f SourceFile,
    number: usize,
    model: Model<'f>,
    module: String,
}

fn has_child(node: Node, kind: &str) -> bool {
    let mut cursor = node.walk();
    node.children(&mut cursor).any(|child| child.kind() == kind)
}

fn is_async(function: Node) -> bool {
    named_children(function)
        .into_iter()
        .any(|child| child.kind() == "function_modifiers" && has_child(child, "async"))
}

impl<'f> Reader<'f> {
    fn module_of(&self, node: Node) -> String {
        let mut inline = Vec::new();
        let mut at = parent(node);
        while let Some(inner) = at {
            if matches!(inner.kind(), "mod_item" | "function_item")
                && let Some(name) = inner.child_by_field_name("name")
            {
                inline.push(plain_name(self.file.text_of(name)));
            }
            at = parent(inner);
        }
        inline.push(self.module.clone());
        inline.reverse();
        inline.join("::")
    }

    /// The path of the type whose `impl` or `trait` holds the node.
    fn owner(&self, node: Node<'f>) -> Option<String> {
        let block = ancestor(node, &["impl_item", "trait_item"])?;
        let written = block
            .child_by_field_name("type")
            .or_else(|| block.child_by_field_name("name"))?;
        let written = written.child_by_field_name("type").unwrap_or(written);
        let text = self.file.text_of(written);
        let known = self.model.resolve_type(written, text);
        Some(known.unwrap_or_else(|| format!("{}::{}", self.module_of(block), plain_name(text))))
    }

    fn path_of(&self, function: Node<'f>) -> Option<String> {
        let name = plain_name(self.file.text_of(function.child_by_field_name("name")?));
        let holder = parent(function)
            .filter(|holder| holder.kind() == "declaration_list")
            .and_then(parent);
        let method = holder.is_some_and(|holder| matches!(holder.kind(), "impl_item" | "trait_item"));
        let owner = if method {
            self.owner(function)?
        } else {
            self.module_of(function)
        };
        Some(format!("{owner}::{name}"))
    }

    /// The function declared in a block around the call, which a bare name means before any item of the module.
    fn local(&self, call: Node<'f>, name: &str) -> Option<String> {
        let mut at = parent(call);
        while let Some(holder) = at {
            let declared = (holder.kind() == "block").then(|| {
                named_children(holder).into_iter().find(|item| {
                    let named = item.child_by_field_name("name");
                    item.kind() == "function_item" && named.is_some_and(|found| self.file.text_of(found) == name)
                })
            });
            if let Some(function) = declared.flatten() {
                return self.path_of(function);
            }
            at = parent(holder);
        }
        None
    }

    /// The path a callee expression names.
    fn named(&self, call: Node<'f>, callee: Node<'f>) -> Option<String> {
        let text = self.file.text_of(callee);
        match callee.kind() {
            "field_expression" => {
                let receiver = callee.child_by_field_name("value")?;
                let name = self.file.text_of(callee.child_by_field_name("field")?);
                let own = self.file.text_of(receiver) == "self";
                own.then(|| self.owner(call))
                    .flatten()
                    .map(|owner| format!("{owner}::{name}"))
            }
            "generic_function" => self.named(call, callee.child_by_field_name("function")?),
            _ => match text.strip_prefix(SELF_TYPE) {
                Some(rest) => self.owner(call).map(|owner| format!("{owner}::{rest}")),
                None => self
                    .local(call, text)
                    .or_else(|| self.model.resolve_written(callee, text)),
            },
        }
    }

    /// The function a spawn is given: a call that makes the future, or a function named as the closure.
    fn task(&self, call: Node<'f>) -> String {
        let given = call
            .child_by_field_name("arguments")
            .and_then(|arguments| named_children(arguments).pop());
        let named = given.and_then(|given| match given.kind() {
            "call_expression" => self.named(given, given.child_by_field_name("function")?),
            "identifier" | "scoped_identifier" => self.named(call, given),
            _ => None,
        });
        named.unwrap_or_default()
    }

    fn label(&self, call: Node) -> String {
        let text = call
            .child_by_field_name("function")
            .map_or("", |function| self.file.text_of(function));
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        format!("{}()", lines.concat())
    }

    fn call(&self, node: Node<'f>) -> Option<Call> {
        let callee = node.child_by_field_name("function")?;
        let (line, column) = (self.file.line(node), node.start_position().column + 1);
        let found = spawn(self.file, &self.model, node);
        let target = self.named(node, callee);
        if found.is_none() && target.is_none() {
            return None;
        }
        let label = self.label(node);
        let direct = found.and_then(|found| {
            let fate = if found.handle {
                fate(self.file, node)
            } else {
                Fate::Dropped
            };
            let (via, waited, task) = (found.via, fate == Fate::Kept, self.task(node));
            let start = Start {
                via,
                waited,
                task,
                site: (self.number, line),
                path: vec![label.clone()],
            };
            (fate != Fate::Handed).then_some(start)
        });
        let awaited = parent(node).is_some_and(|holder| holder.kind() == "await_expression");
        Some(Call {
            line,
            column,
            label,
            direct,
            target,
            awaited,
        })
    }

    /// Whether the closure or `async` block runs while the code around it does.
    fn runs_here(&self, node: Node<'f>) -> bool {
        let Some(holder) = parent(node) else { return false };
        if node.kind() == "async_block" {
            return holder.kind() == "await_expression";
        }
        let Some(call) = parent(holder).filter(|_| holder.kind() == "arguments") else {
            return false;
        };
        let Some(callee) = call.child_by_field_name("function") else {
            return false;
        };
        match callee.kind() {
            "field_expression" => {
                let method = callee
                    .child_by_field_name("field")
                    .map_or("", |name| self.file.text_of(name));
                RUNNING.contains(&method)
            }
            _ => self
                .model
                .resolve(call)
                .is_some_and(|path| SCOPES.contains(&path.as_str())),
        }
    }

    fn read(&self, node: Node<'f>, function: Option<usize>, runs: bool, out: &mut File) {
        let (mut function, mut runs) = (function, runs);
        match node.kind() {
            "function_item" => {
                if let Some(path) = self.path_of(node) {
                    out.functions.push(Function {
                        path,
                        asynchronous: is_async(node),
                        calls: Vec::new(),
                    });
                    (function, runs) = (Some(out.functions.len() - 1), true);
                }
            }
            "closure_expression" | "async_block" => runs = runs && self.runs_here(node),
            "call_expression" => {
                if let Some(call) = self.call(node) {
                    match function.filter(|_| runs) {
                        Some(function) => out.functions[function].calls.push(call),
                        None => out.calls.push(call),
                    }
                }
            }
            _ => {}
        }
        for child in named_children(node) {
            self.read(child, function, runs, out);
        }
    }
}

pub fn read(file: &SourceFile, number: usize) -> File {
    let module = module_name(Path::new(&file.path)).unwrap_or_else(|| file.path.clone());
    let reader = Reader {
        file,
        number,
        model: Model::of(file),
        module,
    };
    let mut out = File {
        functions: Vec::new(),
        calls: Vec::new(),
    };
    reader.read(file.tree.root_node(), None, false, &mut out);
    out
}
