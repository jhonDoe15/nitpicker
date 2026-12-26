//! The `nitpicker:` XPath functions: the Java context facts of `java/context` asked of the PMD tree of one file.
//! Each is a yes-or-no question, so a ruleset handed to PMD, which has no such functions, can read every call as
//! `false()`, as if no fact were known (`languages/java/builds/rulesets/engine/safe/pmd-safe.mts`).
use super::eval::{Focus, Machine};
use super::value::{Item, Seq};
use crate::java::pmd::tree::{ROOT, Value};
use crate::java::types::model::Type;
use std::sync::Arc;

mod changes;
mod leaving;
mod locks;
mod polling;
mod role;
mod spring;
mod units;

pub use units::FileContext;

impl Machine<'_, '_> {
    fn text_of(&self, id: u32, key: &str) -> Option<Arc<str>> {
        match self.tree.attribute(self.file, id, key) {
            Some(Value::Text(text)) => Some(text),
            _ => None,
        }
    }

    fn flag_of(&self, id: u32, key: &str) -> bool {
        matches!(self.tree.attribute(self.file, id, key), Some(Value::Flag(true)))
    }

    fn kids_named(&self, id: u32, name: &str) -> Vec<u32> {
        self.tree.nodes[id as usize]
            .children
            .iter()
            .copied()
            .filter(|kid| self.tree.nodes[*kid as usize].name == name)
            .collect()
    }

    fn name(&self, id: u32) -> &'static str {
        self.tree.nodes[id as usize].name
    }

    fn parent(&self, id: u32) -> u32 {
        self.tree.nodes[id as usize].parent
    }

    fn above(&self, id: u32) -> Option<u32> {
        Some(self.parent(id)).filter(|parent| *parent != ROOT)
    }

    fn below(&self, id: u32) -> impl Iterator<Item = u32> + '_ {
        id + 1..=self.tree.last[id as usize]
    }

    fn class_name(kind: Option<Type>) -> Option<String> {
        match kind {
            Some(Type::Class(name, _)) => Some(name),
            _ => None,
        }
    }
}

/// The `nitpicker:` functions, by name and argument count; `None` for a name that is not one of them.
pub fn call(machine: &Machine, name: &str, arguments: &[Seq], focus: &Focus) -> Option<Seq> {
    if !name.starts_with("nitpicker:") {
        return None;
    }
    if name == "nitpicker:callKind" && arguments.is_empty() {
        let kind = match focus.item {
            Some(Item::Node(node)) => machine.call_kind(*node),
            _ => "",
        };
        return Some(Seq::text(kind));
    }
    let Some(Item::Node(node)) = focus.item else {
        return Some(Seq::flag(false));
    };
    let names: Vec<String> = arguments.iter().map(|argument| machine.string(argument)).collect();
    Some(Seq::flag(match name {
        "nitpicker:runsAt" if !names.is_empty() => machine.runs_at(*node, &names),
        "nitpicker:writtenOnlyAt" if !names.is_empty() => machine.only_at(*node, &names, false),
        "nitpicker:changedOnlyAt" if !names.is_empty() => machine.only_at(*node, &names, true),
        "nitpicker:injected" if names.is_empty() => machine.injected(*node),
        "nitpicker:leavesLoops" if names.is_empty() => machine.leaves_loops(*node),
        "nitpicker:polling" if names.is_empty() => machine.polling(*node),
        "nitpicker:inMemoryLock" if names.is_empty() => machine.in_memory_lock(*node),
        "nitpicker:supportClass" if names.is_empty() => machine.support_class(*node),
        "nitpicker:comparesIdentity" if names.is_empty() => machine.compares_identity(*node),
        "nitpicker:declaresBean" if names.is_empty() => machine.declares_bean(*node),
        "nitpicker:runsAsync" if names.is_empty() => machine.runs_async(*node),
        "nitpicker:reflectedInTests" if names.is_empty() => machine.reflected_in_tests(*node),
        _ => return None,
    }))
}
