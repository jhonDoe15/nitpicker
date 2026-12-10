//! `shared/logic/shorter/guards.mts`: whether a condition may be shortened at all, and which leaves must stay.
use super::candidates::Guard;
use super::skeleton::{leaves_of, Leaf, Skeleton};
use crate::typescript::rules::logic_terms::purity::is_side_effect_free;
use crate::typescript::rules::logic_terms::{is_boolean_valued, key, Term};
use std::collections::HashSet;
use std::rc::Rc;

const MAX_ATOMS: usize = 6;
const MAX_LEAVES: usize = 12;
const FAILING_OPERATORS: [&str; 6] = ["/", "%", "**", "<<", ">>", ">>>"];
const PURE_NAMESPACES: [&str; 3] = ["Math", "Character", "StrictMath"];

pub struct GuardOptions<'a> {
    pub boolean_context: bool,
    pub is_pinned: &'a dyn Fn(&Leaf, &[Rc<Leaf>]) -> bool,
    pub is_boolean: &'a dyn Fn(&Leaf) -> bool,
}

struct Fact {
    keys: HashSet<String>,
    bases: Vec<Term>,
}

fn keys_in(root: &Term, keys: &mut HashSet<String>) {
    keys.insert(key(root));
    root.children.iter().for_each(|child| keys_in(child, keys));
}

fn pure_static(receiver: &str, method: &str) -> bool {
    let methods: &[&str] = match receiver {
        "Number" => &["isNaN", "isFinite", "isInteger", "isSafeInteger"],
        "Double" => &["isNaN", "isFinite", "isInfinite", "compare"],
        "Float" => &["isNaN", "isFinite", "isInfinite"],
        "Integer" | "Long" | "Boolean" => &["compare"],
        "Objects" => &["isNull", "nonNull", "equals"],
        "Array" => &["isArray"],
        _ => &[],
    };
    methods.contains(&method)
}

/// `pureCallKind(callee) === 'static'`.
fn is_static_call(call: &Term) -> bool {
    let Some(callee) = call.children.first().filter(|callee| callee.kind == "member") else { return false };
    let Some(receiver) = callee.children.first().filter(|receiver| receiver.kind == "name") else { return false };
    let (name, method) = (receiver.value().unwrap_or("undefined"), callee.value().unwrap_or("undefined"));
    (PURE_NAMESPACES.contains(&name) && method != "random") || pure_static(name, method)
}

fn call_bases(call: &Term) -> Vec<Term> {
    if is_static_call(call) {
        return Vec::new();
    }
    let Some((callee, arguments)) = call.children.split_first() else { return Vec::new() };
    callee.children.iter().take(1).chain(arguments).cloned().collect()
}

fn collect_bases(node: &Term, found: &mut Vec<Term>) {
    node.children.iter().for_each(|child| collect_bases(child, found));
    match node.kind {
        "member" => found.extend(node.children.iter().take(1).cloned()),
        "index" => found.extend(node.children.iter().cloned()),
        "call" => found.extend(call_bases(node)),
        _ => {}
    }
}

fn bases_of(root: &Term) -> Vec<Term> {
    let mut found = Vec::new();
    collect_bases(root, &mut found);
    found.retain(|base| !matches!(base.kind, "literal" | "this"));
    found
}

fn is_arithmetic_atom(value: &str) -> bool {
    value.contains('/') || value.contains('%') || value.contains("**") || value.contains("<<") || value.contains(">>")
}

fn may_fail(node: &Term) -> bool {
    let own = (node.kind == "binary" && node.value().is_some_and(|operator| FAILING_OPERATORS.contains(&operator)))
        || (node.kind == "name" && node.value().is_some_and(|value| value.starts_with("#value ") && is_arithmetic_atom(value)));
    own || node.children.iter().any(may_fail)
}

fn pin_of(facts: &[Fact], index: usize, base: &Term) -> Option<usize> {
    let wanted = key(base);
    match facts[..index].iter().position(|fact| fact.keys.contains(&wanted)) {
        Some(earlier) => Some(earlier),
        None if index > 0 => None,
        None => Some(index),
    }
}

fn pins_for(facts: &[Fact]) -> Option<HashSet<usize>> {
    let mut pins = HashSet::new();
    for (index, fact) in facts.iter().enumerate() {
        for base in &fact.bases {
            pins.insert(pin_of(facts, index, base)?);
        }
    }
    Some(pins)
}

/// `guardedLeaves`: none when a leaf is a literal, has an effect or may throw by arithmetic, when a leaf's value
/// counts outside a boolean context, when there are too many leaves, or when a leaf reads something an earlier one
/// does not guard.
pub fn guarded_leaves(skeleton: &Skeleton, options: &GuardOptions) -> Option<Guard> {
    let leaves = leaves_of(skeleton);
    let atoms: HashSet<String> = leaves.iter().map(|leaf| key(&leaf.term)).collect();
    let is_safe = leaves.iter().all(|leaf| leaf.term.kind != "literal" && is_side_effect_free(&leaf.term, false) && !may_fail(&leaf.term));
    let is_value_safe = options.boolean_context || leaves.iter().all(|leaf| is_boolean_valued(&leaf.term) || (options.is_boolean)(leaf));
    if !is_safe || !is_value_safe || atoms.len() > MAX_ATOMS || leaves.len() > MAX_LEAVES {
        return None;
    }
    let facts: Vec<Fact> = leaves
        .iter()
        .map(|leaf| {
            let mut keys = HashSet::new();
            keys_in(&leaf.term, &mut keys);
            Fact { keys, bases: bases_of(&leaf.term) }
        })
        .collect();
    let pins = pins_for(&facts)?;
    let pinned = leaves.iter().enumerate().filter(|(index, leaf)| pins.contains(index) || (options.is_pinned)(leaf, &leaves)).map(|(_, leaf)| leaf.id).collect();
    let throwers = leaves.iter().zip(&facts).filter(|(_, fact)| !fact.bases.is_empty()).map(|(leaf, _)| leaf.id).collect();
    Some(Guard { pinned, throwers })
}
