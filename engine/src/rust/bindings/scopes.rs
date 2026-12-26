//! The bindings of a file, the binding each identifier reads, and how long the value of each `let`
//! binding is surely alive.
use super::hints::{Hint, Known, Typer};
use super::{Binding, End, Live};
use crate::rust::rules::support::{View, arguments, callee};
use std::collections::{HashMap, HashSet};
use std::ops::Range;

/// Parents whose identifiers name no local: path segments, labels and lifetimes.
const PATHS: &[&str] = &["scoped_identifier", "scoped_type_identifier", "label", "lifetime"];

/// The holder of the only bindings with a live range.
const LET: &str = "let_declaration";

/// Fields whose identifiers name no local: an item's name, a macro's name, a pattern's type.
const NAMES: &[&str] = &["name", "macro", "type"];

/// The bindings of a file in document order, by name, and the binding each identifier reads.
pub struct Scopes {
    pub list: Vec<Binding>,
    by_name: HashMap<String, Vec<usize>>,
    pub reads: HashMap<u32, usize>,
}

impl Scopes {
    /// The binding a name read at a byte refers to: the last declared whose scope holds the byte.
    fn visible(&self, name: &str, byte: usize) -> Option<usize> {
        let mut declared = self.by_name.get(name)?.iter().rev().copied();
        declared.find(|at| self.list[*at].scope.contains(&byte))
    }

    fn add(&mut self, view: &View, node: u32, holder: u32, hint: Hint, scope: Range<usize>) {
        let name = view.text(node).to_string();
        self.by_name.entry(name.clone()).or_default().push(self.list.len());
        self.list.push(Binding {
            name,
            node,
            holder,
            hint,
            scope,
            live: None,
        });
    }
}

/// The bindings of a file, each typed from the bindings before it, with what each identifier
/// reads and how long each `let` value lives.
pub fn collect(view: &View, typer: &Typer) -> Scopes {
    let mut scopes = Scopes {
        list: Vec::new(),
        by_name: HashMap::new(),
        reads: HashMap::new(),
    };
    for node in view.all() {
        let Some((holder, pattern, scope)) = pattern_of(view, node) else {
            continue;
        };
        let hint = {
            let start = |id: u32| view.nodes[id as usize].start;
            let read = |id: u32| scopes.visible(view.text(id), start(id));
            let known = |id: u32| read(id).map_or(Hint::Unknown, |at| scopes.list[at].hint.clone());
            hint_of(view, typer, holder, pattern, &known)
        };
        for name in view.below(pattern).filter(|inner| binds(view, *inner)) {
            scopes.add(view, name, holder, hint.clone(), scope.clone());
        }
    }
    let declared: HashSet<u32> = scopes.list.iter().map(|binding| binding.node).collect();
    for node in view.all().filter(|node| !declared.contains(node) && local(view, *node)) {
        if let Some(at) = scopes.visible(view.text(node), view.nodes[node as usize].start) {
            scopes.reads.insert(node, at);
        }
    }
    lives(view, &mut scopes);
    scopes
}

/// The node holding the pattern a node binds names with, the pattern, and where the names are
/// visible: the rest of the block for `let`, the body for parameters and `for`, the block for
/// `if let` and `while let`, the arm for `match` and for an `if let` in its guard.
pub(in crate::rust) fn pattern_of(view: &View, node: u32) -> Option<(u32, u32, Range<usize>)> {
    let span = |id: u32| view.nodes[id as usize].start..view.nodes[id as usize].end;
    let after = |from: u32, to: u32| view.nodes[from as usize].end..view.nodes[to as usize].end;
    let pattern = || view.field(node, "pattern");
    let field_of = |id: u32| view.nodes[id as usize].field;
    match view.kind(node) {
        LET => Some((node, pattern()?, after(node, view.parent(node)?))),
        "parameter" => {
            let holder = view.parent(view.parent(node)?)?;
            Some((node, pattern()?, span(view.field(holder, "body")?)))
        }
        "let_condition" => {
            let outer = view.parent(node)?;
            let outer = if view.kind(outer) == "let_chain" {
                view.parent(outer)?
            } else {
                outer
            };
            let guarded = || view.parent(outer).filter(|_| view.kind(outer) == "match_pattern");
            let reached = view
                .field(outer, "consequence")
                .or_else(|| view.field(outer, "body"))
                .or_else(guarded)?;
            Some((node, pattern()?, after(node, reached)))
        }
        "for_expression" => Some((node, pattern()?, span(view.field(node, "body")?))),
        "match_arm" => {
            let mut guarded = view.children(pattern()?).iter().copied();
            let pattern = guarded.find(|inner| field_of(*inner) != Some("condition"))?;
            Some((node, pattern, after(pattern, node)))
        }
        _ => {
            let list = view
                .parent(node)
                .filter(|list| view.kind(*list) == "closure_parameters")?;
            let body = view.field(view.parent(list)?, "body")?;
            Some((list, node, span(body)))
        }
    }
}

/// The hint the names of a pattern get: only a single name has one, from a `let`'s annotation or
/// value or a parameter's type.
fn hint_of(view: &View, typer: &Typer, holder: u32, pattern: u32, known: Known) -> Hint {
    if view.kind(pattern) != "identifier" {
        return Hint::Unknown;
    }
    let ty = view.field(holder, "type");
    match view.kind(holder) {
        LET => typer.declared(ty, view.field(holder, "value"), known),
        "parameter" => typer.declared(ty, None, known),
        _ => Hint::Unknown,
    }
}

/// Whether an identifier may name a local: not a path segment, label, lifetime or item name.
fn local(view: &View, node: u32) -> bool {
    let field = view.nodes[node as usize].field;
    view.kind(node) == "identifier"
        && field.is_none_or(|field| !NAMES.contains(&field))
        && view
            .parent(node)
            .is_none_or(|parent| !PATHS.contains(&view.kind(parent)))
}

/// Whether a node of a pattern binds a name: an identifier that names a local, or the shorthand
/// of a field pattern (`Point { x, .. }`). A bare `None` names the variant.
pub(in crate::rust) fn binds(view: &View, node: u32) -> bool {
    view.kind(node) == "shorthand_field_identifier" || (local(view, node) && view.text(node) != "None")
}

/// Sets where each `let` value is surely alive: to the first read that may end it, else the end of
/// its block.
fn lives(view: &View, scopes: &mut Scopes) {
    let mut ends: HashMap<usize, (usize, End)> = HashMap::new();
    for (node, at) in &scopes.reads {
        if view.kind(scopes.list[*at].holder) != LET {
            continue;
        }
        let Some((byte, by)) = ending(view, *node) else {
            continue;
        };
        let earliest = ends.entry(*at).or_insert((byte, by));
        if byte < earliest.0 {
            *earliest = (byte, by);
        }
    }
    for (at, binding) in scopes.list.iter_mut().enumerate() {
        if view.kind(binding.holder) == LET {
            let (end, by) = ends.get(&at).copied().unwrap_or((binding.scope.end, End::Block));
            binding.live = Some(Live {
                start: binding.scope.start,
                end,
                by,
            });
        }
    }
}

/// Where a read of a binding ends its value, and how: an argument of `drop(..)` or another call,
/// the left side of an assignment, the whole value of a `let`, or `return x`.
fn ending(view: &View, node: u32) -> Option<(usize, End)> {
    let parent = view.parent(node)?;
    let end = |id: u32| view.nodes[id as usize].end;
    let field = view.nodes[node as usize].field;
    match view.kind(parent) {
        "arguments" => {
            let call = view.parent(parent)?;
            let dropped = callee(view, call) == Some("drop") && arguments(view, call).len() == 1;
            Some((end(call), if dropped { End::Dropped(call) } else { End::Moved(call) }))
        }
        "assignment_expression" if field == Some("left") => Some((end(parent), End::Reassigned(parent))),
        LET if field == Some("value") => Some((end(parent), End::Moved(parent))),
        "return_expression" => Some((end(parent), End::Moved(parent))),
        _ => None,
    }
}
