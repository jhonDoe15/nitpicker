//! `Runtime.getRuntime().exec(..)`: a process that keeps the caller's environment when it is given none.
use super::builder::is_elsewhere;
use super::command::{Commands, arguments};
use crate::git_commands::Word;
use crate::java::helpers::call_name;
use crate::java::types::expr::literal_text;
use tree_sitter::Node;

/// The words of a call that keeps the environment, and whether it runs in another folder.
pub fn started<'t>(commands: &Commands<'_, 't>, call: Node<'t>) -> Option<(Vec<Word>, bool)> {
    if call_name(commands.file, call) != "exec" {
        return None;
    }
    let runs = |object: Node| object.kind() == "method_invocation" && call_name(commands.file, object) == "getRuntime";
    let runtime = call.child_by_field_name("object").is_some_and(|object| {
        let held = (object.kind() == "identifier")
            .then(|| commands.declarator(object))
            .flatten();
        runs(
            held.and_then(|held| held.child_by_field_name("value"))
                .unwrap_or(object),
        )
    });
    if !runtime {
        return None;
    }
    let given = arguments(call);
    let (command, moved) = match given[..] {
        [command] => (command, false),
        [command, environment] if environment.kind() == "null_literal" => (command, false),
        [command, environment, folder] if environment.kind() == "null_literal" => {
            (command, is_elsewhere(commands, folder))
        }
        _ => return None,
    };
    let words = match literal_text(commands.file, command) {
        Some(line) => ["sh", "-c", line.as_str()]
            .map(|word| Word::Known(word.to_string()))
            .to_vec(),
        None => commands.listed(&[command]),
    };
    Some((words, moved))
}
