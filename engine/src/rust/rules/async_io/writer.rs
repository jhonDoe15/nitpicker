use super::{Model, View, path};
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::bindings::Bindings;
use crate::rust::rules::support::{LOOPS, arguments, callee, in_test, receiver, report};

pub struct UnflushedWriter;

fn constructor(path: &str) -> bool {
    let Some((ty, method)) = path.rsplit_once("::") else { return false };
    match ty {
        "tokio::io::BufWriter" => matches!(method, "new" | "with_capacity"),
        "tokio::fs::File" => matches!(method, "create" | "create_new" | "open" | "from_std"),
        _ => ty.starts_with("async_compression::tokio::write::")
            && ty.ends_with("Encoder")
            && matches!(method, "new" | "with_quality" | "with_quality_and_params"),
    }
}

fn created<'f>(view: &View<'f>, model: &Model<'f>, declaration: u32) -> bool {
    let Some(mut value) = view.field(declaration, "value") else { return false };
    loop {
        match view.kind(value) {
            "try_expression" | "await_expression" | "parenthesized_expression" => {
                let Some(inner) = view.children(value).first() else { return false };
                value = *inner;
            }
            "call_expression" if matches!(callee(view, value), Some("unwrap" | "expect")) => {
                let Some(inner) = receiver(view, value) else { return false };
                value = inner;
            }
            "call_expression" => return path(view, model, value).is_some_and(|name| constructor(&name)),
            _ => return false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum State {
    Ended,
    Clean,
    Pending,
}

struct Writer<'a, 'f> {
    view: &'a View<'f>,
    model: &'a Model<'f>,
    bindings: &'a Bindings,
    binding: u32,
    lost: bool,
}

impl Writer<'_, '_> {
    fn owns(&self, node: u32) -> bool {
        self.bindings.resolve(node).is_some_and(|binding| binding.node == self.binding)
    }

    fn finish(&mut self, state: State) -> State {
        self.lost |= state == State::Pending;
        State::Ended
    }

    fn sequence(&mut self, nodes: &[u32], state: State) -> State {
        nodes.iter().fold(state, |next, &node| self.walk(node, next))
    }

    fn walk(&mut self, node: u32, state: State) -> State {
        if state == State::Ended || self.lost {
            return State::Ended;
        }
        let view = self.view;
        let children = view.children(node);
        match view.kind(node) {
            "function_item" => state,
            "async_block" if view.parent(node).is_some_and(|id| view.kind(id) == "await_expression")
                && !view.below(node).any(|id| view.kind(id) == "return_expression") => {
                self.sequence(children, state)
            }
            "closure_expression" | "async_block" => {
                let moved = view.marks(node).split_whitespace().any(|mark| mark == "move");
                if moved && view.below(node).any(|inner| self.owns(inner)) {
                    return State::Ended;
                }
                state
            }
            "assignment_expression" if view.field(node, "left").is_some_and(|id| self.owns(id)) => {
                let end = self.sequence(children, state);
                self.finish(end)
            }
            "if_expression" => {
                let start = view.field(node, "condition").map_or(state, |test| self.walk(test, state));
                let yes = view.field(node, "consequence").map_or(start, |body| self.walk(body, start));
                let no = view.field(node, "alternative").map_or(start, |body| self.walk(body, start));
                yes.max(no)
            }
            "match_block" => children.iter().map(|&arm| self.walk(arm, state)).max().unwrap_or(state),
            kind if LOOPS.contains(&kind) => state.max(self.sequence(children, state)),
            "return_expression" => {
                let end = self.sequence(children, state);
                self.finish(end)
            }
            "call_expression" => {
                let next = self.sequence(children, state);
                self.call(node, next)
            }
            "identifier" if self.owns(node) && self.moved(node) => State::Ended,
            _ => self.sequence(children, state),
        }
    }

    fn moved(&self, node: u32) -> bool {
        let view = self.view;
        let Some(parent) = view.parent(node) else { return false };
        match view.kind(parent) {
            "arguments" => {
                let call = view.parent(parent).and_then(|call| path(view, self.model, call));
                call.as_deref() != Some("std::mem::drop")
            }
            "block" => view.children(parent).last() == Some(&node),
            "return_expression" | "field_initializer" | "shorthand_field_initializer" | "tuple_expression" => true,
            "let_declaration" | "assignment_expression" => view.children(parent).last() == Some(&node),
            _ => false,
        }
    }

    fn call(&mut self, node: u32, state: State) -> State {
        let view = self.view;
        let awaited = view.parent(node).is_some_and(|parent| view.kind(parent) == "await_expression");
        if let Some(object) = receiver(view, node) {
            if !self.owns(object) {
                return state;
            }
            let method = callee(view, node).unwrap_or_default();
            return match method {
                "into_inner" => self.finish(state),
                "flush" | "shutdown" if awaited => State::Clean,
                name if awaited && (name == "write" || name.starts_with("write_")) => State::Pending,
                _ => state,
            };
        }
        let args = arguments(view, node);
        let Some(&last) = args.last() else { return state };
        match path(view, self.model, node).as_deref() {
            Some("std::mem::drop") if self.owns(last) => self.finish(state),
            Some("tokio::io::copy" | "tokio::io::copy_buf") if awaited && view.kind(last) == "reference_expression"
                && view.children(last).last().is_some_and(|&id| self.owns(id)) => State::Clean,
            Some("std::result::Result::Err" | "core::result::Result::Err") if self.tail_error(node) => State::Ended,
            _ => state,
        }
    }

    fn tail_error(&self, node: u32) -> bool {
        let view = self.view;
        let mut at = node;
        while let Some(parent) = view.parent(at) {
            match view.kind(parent) {
                "return_expression" | "function_item" | "async_block" | "closure_expression" => return true,
                "block" | "match_arm" if view.children(parent).last() != Some(&at) => return false,
                "block" | "if_expression" | "else_clause" | "match_arm" | "match_block" | "match_expression" => {}
                _ => return false,
            }
            at = parent;
        }
        false
    }
}

impl crate::engine::FileRule for UnflushedWriter {
    fn id(&self) -> &'static str {
        "no-unflushed-async-writer"
    }

    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let view = View::of(file);
        if !file.text.contains("write") {
            return;
        }
        let model = Model::of(file);
        for declaration in view.all().filter(|&id| view.kind(id) == "let_declaration") {
            if !created(&view, &model, declaration) || in_test(&view, declaration) {
                continue;
            }
            let Some(binding) = view.field(declaration, "pattern") else { continue };
            let Some(block) = view.parent(declaration) else { continue };
            let bindings = view.bindings();
            let mut writer = Writer { view: &view, model: &model, bindings: &bindings, binding, lost: false };
            let statements = view.children(block);
            let after = statements.partition_point(|&id| id <= declaration);
            let end = writer.sequence(&statements[after..], State::Clean);
            if writer.lost || end == State::Pending {
                let name = view.text(binding);
                let message = format!(
                    "Buffered writes to `{name}` may be lost. Await `{name}.flush()` or `{name}.shutdown()` \
                     before dropping the writer or taking its inner value."
                );
                report(&view, binding, self.id(), message, out);
            }
        }
    }
}
