//! Whether a function of the project sends a message to a chat, by its name and by what it takes.
use super::super::types::Types;
use crate::rust::rules::support::View;

const NAMES: &[&str] = &["reply", "say", "send_reply", "send_msg", "send_message"];
const PLACES: &[&str] = &["room", "rooms", "chat", "chats"];
/// Crates whose channels are places of a chat, not of a broker.
const LIBRARIES: &[&str] = &[
    "serenity",
    "poise",
    "twilight_model",
    "slack_morphism",
    "matrix_sdk",
    "ruma",
    "teloxide",
];

/// The words of a written name or type, `ChannelId` as `channel` and `id`.
fn words(written: &str) -> Vec<String> {
    let spaced = written.chars().fold(String::new(), |mut words, letter| {
        if letter.is_uppercase() && words.ends_with(char::is_lowercase) {
            words.push(' ');
        }
        words.push(letter);
        words
    });
    spaced
        .split(|letter: char| !letter.is_alphabetic())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Whether words name a room or a chat, or the id of a channel.
fn names_a_place(words: &[String]) -> bool {
    words.iter().any(|word| PLACES.contains(&word.as_str()))
        || words
            .windows(2)
            .any(|pair| matches!(pair[0].as_str(), "channel" | "channels") && pair[1].starts_with("id"))
}

fn of_a_chat_library(view: &View, types: &Types, parameter: u32) -> bool {
    view.field(parameter, "type")
        .and_then(|written| types.written(written))
        .is_some_and(|path| {
            let root = path.split("::").next().unwrap_or_default();
            LIBRARIES.contains(&root) && path.to_lowercase().contains("channel")
        })
}

/// Whether the name says it replies, `reply_` covering `reply_fmt` and its like, and the parameters or the type it
/// belongs to name a chat.
pub fn chat_reply(view: &View, types: &Types, function: u32, name: &str, owner: &str) -> bool {
    if !NAMES.contains(&name) && !name.starts_with("reply_") {
        return false;
    }
    let Some(parameters) = view.field(function, "parameters") else {
        return false;
    };
    names_a_place(&words(view.text(parameters)))
        || names_a_place(&words(owner))
        || view
            .children(parameters)
            .iter()
            .any(|parameter| of_a_chat_library(view, types, *parameter))
}
