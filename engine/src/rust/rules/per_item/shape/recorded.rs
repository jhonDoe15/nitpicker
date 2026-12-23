use crate::rust::rules::support::{View, arguments, callee, calls, outer_function, receiver};

const SENDING: &[&str] = &["send", "publish", "deliver", "dispatch", "notify"];
const OUTSIDE: &[&str] = &["mail", "smtp", "sms", "webhook", "notif", "publisher", "gateway"];

fn sends_outside(view: &View, call: u32) -> bool {
    let Some(name) = callee(view, call) else { return false };
    if name == "send" && receiver(view, call).is_some() && arguments(view, call).is_empty() {
        return true;
    }
    let verb = SENDING.iter().any(|verb| name == *verb || name.strip_prefix(verb).is_some_and(|rest| rest.starts_with('_')));
    let named = view.field(call, "function").map_or(String::new(), |function| view.text(function).to_ascii_lowercase());
    verb && OUTSIDE.iter().any(|target| named.contains(target))
}

fn reads_rows(view: &View, call: u32) -> bool {
    view.text(call).to_ascii_lowercase().contains("select")
}

pub fn records_a_send(view: &View, around: u32, call: u32) -> bool {
    let start = view.nodes[call as usize].start;
    !reads_rows(view, call) && calls(view, around).into_iter().any(|earlier| view.nodes[earlier as usize].end < start && sends_outside(view, earlier))
}

pub fn own_transaction(view: &View, call: u32) -> bool {
    outer_function(view, call).is_some_and(|function| {
        calls(view, function).into_iter().any(|inner| callee(view, inner) == Some("begin"))
    })
}
