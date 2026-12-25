//! What a finding says: the kept text first, then what is done again for every chunk, then the faster form.
use super::adds::{Add, Join};
use super::long::Reason;
use super::looks::Looks;

const QUADRATIC: &str = "so one long message takes quadratic time";

fn split_note(looks: &Looks) -> &'static str {
    let long_separator = looks.separators.iter().any(|separator| separator.chars().count() > 1);
    match long_separator {
        true => {
            " The separator has several characters, so it can be split between two chunks: look at the end of \
             the part before too."
        }
        false => "",
    }
}

pub fn of(add: &Add, looks: &Looks, reason: Reason) -> Option<String> {
    let name = &add.name;
    if add.join != Join::Text {
        let how = match add.join {
            Join::Call(called) => format!("joined with each chunk by `{called}`"),
            _ => "copied into a new array with each chunk".to_string(),
        };
        return (!looks.join_waits).then(|| {
            format!(
                "`{name}` is {how}, so all of it is copied for every chunk, {QUADRATIC}. Keep the bytes in a \
                 list until \
                 there are enough of them, then join them once."
            )
        });
    }
    let call = *looks.calls.first()?;
    Some(match (reason, call) {
        (_, "JSON.parse") => format!(
            "`{name}` is parsed from its start with `JSON.parse` for every chunk, {QUADRATIC}. Keep the parts \
             in a list \
             and parse once, at the end of the message."
        ),
        (Reason::Length, _) => format!(
            "`{name}` is searched from its start with `{call}` for every chunk, which copies the whole text each time, \
             {QUADRATIC}. Remember the length once the header is found, then only compare lengths until \
              enough has arrived."
        ),
        _ => format!(
            "`{name}` is searched from its start with `{call}` for every chunk, which copies the whole text each time, \
             {QUADRATIC}. Search only the new chunk for the end of the message, keep the parts in a list and join them \
             once.{}",
            split_note(looks)
        ),
    })
}
