//! `insertionSlot` (`map-slot.mts`): the outermost statement around the lookup, after the list's declaration, that the
//! table can be built before.
use crate::typescript::rules::repeated_runs::{Role, callback_role, is_function};
use crate::typescript::rules::support::view::Node;

const STATEMENT_LISTS: &[&str] = &["BlockStatement", "Program", "StaticBlock"];
const LINE_BREAKS: &[char] = &['\n', '\r', '\u{2028}', '\u{2029}'];

pub struct Slot<'v> {
    pub statement: Node<'v>,
    pub indent: String,
}

fn indent_before(text: &str, statement: Node) -> Option<String> {
    let before = &text[..statement.start() as usize];
    let line = before.rsplit(LINE_BREAKS).next()?;
    line.chars()
        .all(|character| matches!(character, ' ' | '\t'))
        .then(|| line.to_string())
}

pub fn insertion_slot<'v>(text: &str, call: Node<'v>, declaration: Node) -> Option<Slot<'v>> {
    let statement = call
        .ancestors()
        .take_while(|ancestor| !is_function(*ancestor) || callback_role(*ancestor) == Some(Role::Callback))
        .filter(|ancestor| {
            ancestor
                .parent()
                .is_some_and(|holder| STATEMENT_LISTS.contains(&holder.kind()))
        })
        .filter(|statement| statement.start() >= declaration.end())
        .last()?;
    let indent = indent_before(text, statement)?;
    Some(Slot { statement, indent })
}
