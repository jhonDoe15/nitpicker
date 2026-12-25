use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::bindings::{Binding, Bindings, End, Hint, base};
use crate::rust::rules::support::{View, arguments, callee, receiver, report};

const ID: &str = "no-dangling-raw-pointer";

const POINTS: &[&str] = &["as_ptr", "as_mut_ptr", "as_mut_ptr_range", "as_ptr_range"];

const OWNERS: &[&str] = &["Vec", "String", "VecDeque", "BytesMut"];

const GROWS: &[&str] = &[
    "push",
    "push_str",
    "push_back",
    "push_front",
    "insert",
    "insert_str",
    "extend",
    "extend_from_slice",
    "extend_from_within",
    "reserve",
    "reserve_exact",
    "resize",
    "resize_with",
    "append",
    "shrink_to",
    "shrink_to_fit",
];

const ACCESSES: &[&str] = &[
    "read",
    "write",
    "read_unaligned",
    "write_unaligned",
    "read_volatile",
    "write_volatile",
    "write_bytes",
    "copy_to",
    "copy_from",
    "copy_to_nonoverlapping",
    "copy_from_nonoverlapping",
];

const MOVES: &[&str] = &[
    "add",
    "sub",
    "offset",
    "wrapping_add",
    "wrapping_sub",
    "wrapping_offset",
    "cast",
];

const TAKERS: &[&str] = &[
    "from_raw_parts",
    "from_raw_parts_mut",
    "from_ptr",
    "read",
    "write",
    "read_unaligned",
    "write_unaligned",
    "copy",
    "copy_nonoverlapping",
    "write_bytes",
];

pub struct DanglingRawPointer;

struct Spoiled {
    at: u32,
    how: String,
}

impl FileRule for DanglingRawPointer {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        if !file.text.contains("_ptr") {
            return;
        }
        let view = View::of(file);
        let bindings = view.bindings();
        for pointer in bindings.all() {
            let Some(owner) = owner_of(&view, &bindings, pointer) else {
                continue;
            };
            let Some(body) = bindings.body(pointer.holder) else {
                continue;
            };
            let Some(spoiled) = spoiled(&view, &bindings, pointer, owner, body.node) else {
                continue;
            };
            let Some(used) = used_after(&view, &bindings, pointer, &spoiled, body.node) else {
                continue;
            };
            let line = view.place(&view.file.text, view.nodes[spoiled.at as usize].start).0;
            let message = format!(
                "`{}` points into `{}`, and `{}` on line {line} frees or may move that buffer, so this use reads freed \
                 memory: take the pointer after the last change, or keep an index.",
                pointer.name, owner.name, spoiled.how
            );
            report(&view, used, ID, message, out);
        }
    }
}

fn owner_of<'b>(view: &View, bindings: &'b Bindings, pointer: &Binding) -> Option<&'b Binding> {
    if view.kind(pointer.holder) != "let_declaration" || view.field(pointer.holder, "pattern") != Some(pointer.node) {
        return None;
    }
    let value = behind(view, view.field(pointer.holder, "value")?)?;
    let taken = view.kind(value) == "call_expression"
        && callee(view, value).is_some_and(|name| POINTS.contains(&name))
        && arguments(view, value).is_empty();
    if !taken {
        return None;
    }
    let owner = bindings.resolve(receiver(view, value)?)?;
    let Hint::Written(written) = &owner.hint else {
        return None;
    };
    (OWNERS.contains(&base(written)) && !reserved(view, bindings, owner, value)).then_some(owner)
}

fn behind(view: &View, value: u32) -> Option<u32> {
    let mut at = value;
    loop {
        at = match view.kind(at) {
            "type_cast_expression" => view.field(at, "value")?,
            "unsafe_block" | "block" | "expression_statement" => *view.children(at).last()?,
            "call_expression" if callee(view, at).is_some_and(|name| MOVES.contains(&name)) => receiver(view, at)?,
            _ => return Some(at),
        };
    }
}

fn reserved(view: &View, bindings: &Bindings, owner: &Binding, taken: u32) -> bool {
    let made = view
        .field(owner.holder, "value")
        .is_some_and(|value| view.text(value).contains("with_capacity"));
    let before = view.nodes[taken as usize].start;
    made || view
        .all()
        .take_while(|node| view.nodes[*node as usize].start < before)
        .any(|node| {
            view.kind(node) == "call_expression"
                && callee(view, node).is_some_and(|name| name.starts_with("reserve"))
                && receiver(view, node)
                    .and_then(|on| bindings.resolve(on))
                    .is_some_and(|on| on.node == owner.node)
        })
}

fn spoiled(view: &View, bindings: &Bindings, pointer: &Binding, owner: &Binding, body: u32) -> Option<Spoiled> {
    let taken = view.nodes[pointer.holder as usize].end;
    let held = matches!(&owner.hint, Hint::Written(written) if !written.starts_with('&'));
    view.below(body)
        .filter(|node| view.nodes[*node as usize].start >= taken)
        .find_map(|node| {
            if bindings.body(node).is_none_or(|around| around.node != body) {
                return None;
            }
            if view.kind(node) == "assignment_expression" {
                let left = view.field(node, "left")?;
                let reassigned = held && bindings.resolve(left).is_some_and(|read| read.node == owner.node);
                return reassigned.then(|| Spoiled {
                    at: node,
                    how: format!("{} = ..", owner.name),
                });
            }
            if view.kind(node) != "call_expression" {
                return None;
            }
            let name = callee(view, node)?;
            let ends = owner.live.as_ref().is_some_and(|live| live.by == End::Dropped(node));
            if ends && held {
                return Some(Spoiled {
                    at: node,
                    how: format!("drop({})", owner.name),
                });
            }
            let on = bindings.resolve(receiver(view, node)?)?;
            (on.node == owner.node && GROWS.contains(&name)).then(|| Spoiled {
                at: node,
                how: format!("{}.{name}(..)", owner.name),
            })
        })
}

fn used_after(view: &View, bindings: &Bindings, pointer: &Binding, spoiled: &Spoiled, body: u32) -> Option<u32> {
    let from = view.nodes[spoiled.at as usize].end;
    for node in view.below(body).filter(|node| view.nodes[*node as usize].start >= from) {
        if !bindings.resolve(node).is_some_and(|read| read.node == pointer.node) {
            continue;
        }
        if retaken(view, node) {
            return None;
        }
        if accesses(view, node) && on_one_path(view, spoiled.at, node, body) {
            return Some(node);
        }
    }
    None
}

fn retaken(view: &View, node: u32) -> bool {
    view.parent(node)
        .is_some_and(|outer| view.kind(outer) == "assignment_expression" && view.field(outer, "left") == Some(node))
}

fn accesses(view: &View, node: u32) -> bool {
    let mut at = node;
    loop {
        let Some(outer) = view.parent(at) else { return false };
        match view.kind(outer) {
            "unary_expression" => return view.marks(outer) == "*",
            "parenthesized_expression" | "type_cast_expression" => at = outer,
            "field_expression" => {
                let Some(call) = view.parent(outer) else { return false };
                match callee(view, call) {
                    Some(name) if ACCESSES.contains(&name) => return true,
                    Some(name) if MOVES.contains(&name) => at = call,
                    _ => return false,
                }
            }
            "arguments" => {
                let Some(call) = view.parent(outer) else { return false };
                return receiver(view, call).is_none()
                    && callee(view, call).is_some_and(|name| TAKERS.contains(&name) || foreign(view, name));
            }
            _ => return false,
        }
    }
}

fn foreign(view: &View, name: &str) -> bool {
    view.all()
        .filter(|node| view.kind(*node) == "foreign_mod_item")
        .any(|block| {
            view.below(block)
                .any(|item| view.field(item, "name").is_some_and(|found| view.text(found) == name))
        })
}

fn on_one_path(view: &View, change: u32, used: u32, body: u32) -> bool {
    let holds = |outer: u32, inner: u32| {
        let (outer, inner) = (&view.nodes[outer as usize], &view.nodes[inner as usize]);
        outer.start <= inner.start && inner.end <= outer.end
    };
    let mut at = change;
    while let Some(outer) = view.parent(at).filter(|_| at != body) {
        if holds(outer, used) {
            let arms = matches!(view.kind(outer), "if_expression" | "match_block");
            return !arms;
        }
        if view.kind(outer) == "block" {
            let leaves = view.children(outer).iter().any(|statement| {
                let text = view.text(*statement);
                ["return", "break", "continue", "panic!"]
                    .iter()
                    .any(|word| text.starts_with(word))
            });
            if leaves {
                return false;
            }
        }
        at = outer;
    }
    true
}
