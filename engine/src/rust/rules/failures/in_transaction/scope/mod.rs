pub mod begun;
pub mod statements;

use crate::rust::bindings::Bindings;
use crate::rust::rules::support::{View, callee, in_test, receiver};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Named,
    Closure { begin: u32 },
    Parameter,
}

pub struct File<'f> {
    pub view: View<'f>,
    pub bindings: Rc<Bindings>,
    pub reads: HashMap<u32, Vec<u32>>,
}

pub struct Scope {
    pub kind: Kind,
    pub end: u32,
    pub home: u32,
    pub names: HashSet<u32>,
}

const LENDS: &[&str] = &["as_mut", "deref_mut", "as_ref", "deref", "borrow_mut"];
const BOXES: &[&str] = &["boxed", "scope_boxed", "boxed_local"];

impl<'f> File<'f> {
    pub fn of(view: View<'f>) -> File<'f> {
        let bindings = view.bindings();
        let mut reads: HashMap<u32, Vec<u32>> = HashMap::new();
        for node in view.all() {
            if let Some(binding) = bindings.resolve(node) {
                reads.entry(binding.node).or_default().push(node);
            }
        }
        File { view, bindings, reads }
    }

    pub fn reads_of(&self, binding: u32) -> &[u32] {
        self.reads.get(&binding).map(Vec::as_slice).unwrap_or_default()
    }

    pub fn start(&self, node: u32) -> usize {
        self.view.nodes[node as usize].start
    }

    pub fn covers(&self, outer: u32, inner: u32) -> bool {
        self.view.below(outer).contains(&inner)
    }

    pub fn is_field(&self, node: u32, name: &str) -> bool {
        self.view.nodes[node as usize].field == Some(name)
    }

    pub fn is_tail(&self, node: u32) -> bool {
        let Some(block) = self.view.parent(node).filter(|outer| self.view.kind(*outer) == "block") else {
            return false;
        };
        let ends = self.view.kind(node) != "let_declaration" && !self.view.text(node).ends_with(';');
        ends && self.view.children(block).last() == Some(&node)
    }
}

pub fn is_test_code(view: &View, node: u32) -> bool {
    let mut outer = std::iter::successors(Some(node), |at| view.parent(*at));
    let is_named_tests = |item: u32| view.field(item, "name").is_some_and(|name| view.text(name) == "tests");
    in_test(view, node) || outer.any(|item| view.kind(item) == "mod_item" && is_named_tests(item))
}

pub fn method_on(view: &View, value: u32) -> Option<u32> {
    let field = view
        .parent(value)
        .filter(|outer| view.kind(*outer) == "field_expression")?;
    let outer = view
        .parent(field)
        .filter(|_| view.field(field, "value") == Some(value))?;
    let call = if view.kind(outer) == "generic_function" {
        view.parent(outer)?
    } else {
        outer
    };
    (view.kind(call) == "call_expression" && receiver(view, call) == Some(value)).then_some(call)
}

pub fn given_to(view: &View, value: u32) -> Option<u32> {
    let list = view.parent(value).filter(|outer| view.kind(*outer) == "arguments")?;
    view.parent(list).filter(|call| view.kind(*call) == "call_expression")
}

pub fn lent(view: &View, read: u32) -> u32 {
    let mut at = read;
    loop {
        let outer = view.parent(at).filter(|outer| {
            let kind = view.kind(*outer);
            let is_star = kind == "unary_expression" && view.marks(*outer) == "*";
            is_star || matches!(kind, "reference_expression" | "parenthesized_expression")
        });
        let borrowed =
            || method_on(view, at).filter(|call| callee(view, *call).is_some_and(|name| LENDS.contains(&name)));
        match outer.or_else(borrowed) {
            Some(next) => at = next,
            None => return at,
        }
    }
}

pub fn closure_home(view: &View, closure: u32) -> Option<(u32, u32)> {
    let mut at = view.field(closure, "body")?;
    let mut home = closure;
    loop {
        at = match view.kind(at) {
            "block" if view.children(at).len() == 1 && holds_a_future(view, view.children(at)[0]) => {
                view.children(at)[0]
            }
            "async_block" => {
                home = at;
                return Some((home, *view.children(at).last()?));
            }
            "call_expression" if callee(view, at).is_some_and(|name| BOXES.contains(&name)) => receiver(view, at)?,
            "call_expression"
                if view
                    .field(at, "function")
                    .is_some_and(|path| view.text(path).ends_with("Box::pin")) =>
            {
                *view.children(view.field(at, "arguments")?).first()?
            }
            _ => return Some((home, at)),
        };
    }
}

fn holds_a_future(view: &View, node: u32) -> bool {
    let text = view.text(node);
    view.kind(node) == "async_block"
        || text.starts_with("Box::pin(")
        || BOXES
            .iter()
            .any(|name| view.kind(node) == "call_expression" && callee(view, node) == Some(name))
}
