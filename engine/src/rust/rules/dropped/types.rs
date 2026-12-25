//! What the file says about the types of the values the rule judges, and the paths of the functions it calls.
use crate::rust::bindings::{Hint, Typer, head};
use crate::rust::rules::crates::resolved;
use crate::rust::rules::support::{View, arguments, callee, receiver};

const OPENING: &[&str] = &["open", "create", "create_new"];
const BUFFERS: &[&str] = &["io::BufWriter", "io::LineWriter"];
const ROOTS: &[&str] = &["std", "tokio"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    File,
    Command,
}

/// What the file says about the types of its values.
pub struct Types<'v, 'f> {
    view: &'v View<'f>,
    typer: Typer<'v, 'f>,
}

/// The path without its root when it starts in `std` or `tokio`, and whether it is `tokio`.
pub fn standard(path: &str) -> Option<(&str, bool)> {
    let (root, rest) = path.split_once("::")?;
    ROOTS.contains(&root).then_some((rest, root == "tokio"))
}

/// A written type without references, `mut`, lifetimes and generic arguments.
pub fn plain(written: &str) -> String {
    let mut text = written.trim_start_matches('&').trim_start();
    if text.starts_with('\'') {
        text = text.split_once(' ').map_or(text, |(_, rest)| rest);
    }
    head(text.trim_start_matches("mut ").trim_start()).trim().to_string()
}

impl<'v, 'f> Types<'v, 'f> {
    pub fn of(view: &'v View<'f>) -> Types<'v, 'f> {
        Types {
            view,
            typer: Typer::new(view),
        }
    }

    /// The written type a node names, `Self` read as the type of the `impl`.
    pub fn written(&self, ty: u32) -> Option<String> {
        match self.typer.written(ty) {
            Hint::Written(text) => Some(plain(&text)),
            _ => None,
        }
    }

    /// The written type of a value.
    pub fn of_value(&self, node: u32) -> Option<String> {
        let bindings = self.view.bindings();
        let known = |read: u32| {
            bindings
                .resolve(read)
                .map_or(Hint::Unknown, |binding| binding.hint.clone())
        };
        match self.typer.value(node, &known) {
            Hint::Written(text) => Some(plain(&text)),
            _ => None,
        }
    }

    /// The expression a `let` gave the name `node` reads.
    pub fn given(&self, node: u32) -> Option<u32> {
        let bindings = self.view.bindings();
        let holder = bindings.resolve(node)?.holder;
        self.view
            .field(holder, "value")
            .filter(|_| self.view.kind(holder) == "let_declaration")
    }

    /// Whether a value is a `File` or a `Command` of `std` or `tokio`, and which.
    pub fn kind(&self, node: u32, depth: usize) -> Option<(Kind, bool)> {
        let view = self.view;
        if depth > 8 {
            return None;
        }
        let written = self.of_value(node);
        if let Some(found) = written
            .as_deref()
            .and_then(standard)
            .filter(|found| !BUFFERS.contains(&found.0))
        {
            let kind = match found.0 {
                "fs::File" => Some(Kind::File),
                "process::Command" => Some(Kind::Command),
                _ => None,
            };
            return kind.map(|kind| (kind, found.1));
        }
        match view.kind(node) {
            "identifier" => self.kind(self.given(node)?, depth + 1),
            "try_expression" | "await_expression" | "reference_expression" | "parenthesized_expression" => {
                self.kind(*view.children(node).last()?, depth + 1)
            }
            "call_expression" => {
                let function = view.field(node, "function")?;
                if let Some(inner) = receiver(view, node) {
                    let opened = callee(view, node) == Some("open");
                    return self
                        .opened(inner)
                        .filter(|_| opened)
                        .map(|tokio| (Kind::File, tokio))
                        .or_else(|| self.kind(inner, depth + 1));
                }
                let path = path(view, function)?;
                let (rest, tokio) = standard(&path)?;
                if rest == "process::Command::new" {
                    return Some((Kind::Command, tokio));
                }
                if let Some(buffered) = rest.rsplit_once("::").filter(|(of, _)| BUFFERS.contains(of)) {
                    let given = arguments(view, node);
                    let inner = match buffered.1 {
                        "new" => given.first(),
                        "with_capacity" => given.get(1),
                        _ => None,
                    };
                    return self.kind(*inner?, depth + 1);
                }
                rest.strip_prefix("fs::File::")
                    .filter(|name| OPENING.contains(name))
                    .map(|_| (Kind::File, tokio))
            }
            _ => None,
        }
    }

    /// Whether a chain of calls starts at `OpenOptions`, and whether at tokio's.
    fn opened(&self, node: u32) -> Option<bool> {
        let mut root = node;
        while let Some(inner) = receiver(self.view, root) {
            root = inner;
        }
        let path = path(self.view, self.view.field(root, "function")?)?;
        let (rest, tokio) = standard(&path)?;
        matches!(rest, "fs::OpenOptions::new" | "fs::File::options").then_some(tokio)
    }
}

/// The path a function is called by; one written from `tokio` in a package the model finds no dependency for is taken
/// as written.
pub fn path(view: &View, function: u32) -> Option<String> {
    let written = view.text(function);
    resolved(view, function).or_else(|| written.starts_with("tokio::").then(|| written.to_string()))
}
