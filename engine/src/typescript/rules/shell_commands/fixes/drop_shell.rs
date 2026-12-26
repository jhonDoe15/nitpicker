//! `dropShellFix`: a written command without shell syntax runs without the `shell: true` option.
use super::{SHELL_SYNTAX, quoted};
use crate::typescript::rules::Context;
use crate::typescript::rules::patterns::syntax::string_value;
use crate::typescript::rules::security_values::is_true;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{is_plain_object, key_name, removing_property};
use crate::typescript::rules::support::view::Node;
use crate::typescript::strings::is_space;

fn words_of(command: Node) -> Option<Vec<String>> {
    let text = string_value(Some(command)).filter(|_| command.is("Literal"))?;
    let words: Vec<String> = text
        .split(is_space)
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect();
    (!words.is_empty() && !SHELL_SYNTAX.is_match(&text)).then_some(words)
}

fn shell_removal(context: &Context, options: Node) -> Option<Edit> {
    let mut properties = options.nodes("properties").into_iter();
    let shell = properties.find(|property| key_name(*property).as_deref() == Some("shell"))?;
    let on = shell.node("value").is_some_and(is_true);
    on.then(|| removing_property(context, shell)).flatten()
}

fn is_plain_list(list: Node) -> bool {
    list.list("elements")
        .into_iter()
        .all(|element| element.is_some_and(|element| !element.is("SpreadElement")))
}

pub fn drop_shell_fix(context: &Context, call: Node) -> Option<Vec<Edit>> {
    let arguments = call.nodes("arguments");
    let command = arguments.first().copied()?;
    let list = arguments.get(1).copied().filter(|second| second.is("ArrayExpression"));
    let options = arguments
        .get(if list.is_some() { 2 } else { 1 })
        .copied()
        .filter(|options| is_plain_object(Some(*options)))?;
    let removal = shell_removal(context, options)?;
    let words = words_of(command)?;
    let (program, rest) = words.split_first()?;
    let kept = !program.contains('=') && list.is_none_or(|list| rest.is_empty() && is_plain_list(list));
    if !kept {
        return None;
    }
    if rest.is_empty() {
        return Some(vec![removal]);
    }
    let list: Vec<String> = rest.iter().map(|word| quoted(word)).collect();
    let text = format!("{}, [{}]", quoted(program), list.join(", "));
    Some(vec![Edit::replace(command.start(), command.end(), text), removal])
}
