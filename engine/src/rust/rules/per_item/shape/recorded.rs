use crate::rust::rules::support::{View, arguments, callee, calls, outer_function, receiver};

const SENDING: &[&str] = &["send", "publish", "deliver", "dispatch"];
const OUTSIDE: &[&str] = &["mail", "smtp", "sms", "webhook", "publisher", "gateway"];
const STATEMENTS: &[&str] = &["update", "insert", "delete"];
const HELPERS: &[&str] = &["mark", "record", "set", "update", "save", "insert", "delete"];
const DATABASES: &[&str] = &["pool", "db", "conn"];

fn starts_with_word(name: &str, words: &[&str]) -> bool {
    words
        .iter()
        .any(|word| name == *word || name.strip_prefix(word).is_some_and(|rest| rest.starts_with('_')))
}

fn sends_outside(view: &View, call: u32) -> bool {
    let Some(name) = callee(view, call) else { return false };
    let named = view
        .field(call, "function")
        .map_or(String::new(), |function| view.text(function).to_ascii_lowercase());
    starts_with_word(name, SENDING) && OUTSIDE.iter().any(|target| named.contains(target))
}

fn writes(view: &View, call: u32, direct: bool) -> bool {
    if !direct {
        return callee(view, call).is_some_and(|name| starts_with_word(name, HELPERS));
    }
    let text = view.text(call).to_ascii_lowercase();
    text.split(|letter: char| !letter.is_ascii_alphabetic())
        .any(|word| STATEMENTS.contains(&word))
}

fn runs_before(view: &View, earlier: u32, call: u32) -> bool {
    let mut block = Some(earlier);
    while let Some(node) = block.filter(|node| view.kind(*node) != "block") {
        block = view.parent(node);
    }
    let Some(block) = block else { return false };
    let (block, earlier, call) = (
        &view.nodes[block as usize],
        &view.nodes[earlier as usize],
        &view.nodes[call as usize],
    );
    earlier.end < call.start && block.start <= call.start && call.end <= block.end
}

pub fn records_a_send(view: &View, around: u32, call: u32, direct: bool) -> bool {
    writes(view, call, direct)
        && calls(view, around)
            .into_iter()
            .any(|earlier| sends_outside(view, earlier) && runs_before(view, earlier, call))
}

fn begins_on_a_database(view: &View, call: u32) -> bool {
    callee(view, call) == Some("begin")
        && arguments(view, call).is_empty()
        && receiver(view, call).is_some_and(|on| {
            let text = view.text(on).to_ascii_lowercase();
            DATABASES.iter().any(|database| text.contains(database))
        })
}

pub fn own_transaction(view: &View, call: u32) -> bool {
    outer_function(view, call).is_some_and(|function| {
        let inside = calls(view, function);
        inside.iter().any(|inner| begins_on_a_database(view, *inner))
            && inside.iter().any(|inner| callee(view, *inner) == Some("commit"))
    })
}
