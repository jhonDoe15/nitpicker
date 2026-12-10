//! REDOS, rebuilt from what SpotBugs 4.9.8 with FindSecBugs 1.14.0 reports on lab code and on thousands of generated
//! regular expressions: a constant regular expression handed to `Pattern.compile(String)` or `String.matches(String)`
//! (not the overloads with flags, `Pattern.matches`, `replaceAll` or `split`) whose text the check below flags, at
//! priority 2, once per line and method.
//!
//! The check reads the text character by character, not as a regular expression. A character right after a
//! backslash is skipped, even when that backslash is itself escaped. `(` and `[` open a level; `)` and `]` close the
//! innermost one, whichever character opened it, or the outermost level when none is open. A quantifier is a `+`,
//! `*` or `?` right after the closing character; braces never count. Closing a level with a quantifier reports when
//! something inside that level was closed with a quantifier too, and marks the level around it either way; a level
//! closed by `)` also hands its mark to the level around it. So `([a-z]+)+`, `((a)+)+` and `(([a-z]+))+` report, and
//! `(a+)+`, `([a-z])+`, `[a]+[b]+` and `([a-z]+){2}` do not.
use crate::engine::source::walk;
use crate::java::spotbugs::crypto::values::{Held, held};
use crate::java::spotbugs::{Context, place};
use std::collections::HashSet;
use tree_sitter::Node;

pub const PATTERNS: &[&str] = &["REDOS"];

/// Whether FindSecBugs takes a regular expression's text as one that backtracks badly. Each level holds whether
/// something inside it was closed with a quantifier.
pub fn vulnerable(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let mut levels = vec![false];
    for (at, &char) in chars.iter().enumerate() {
        if at > 0 && chars[at - 1] == '\\' {
            continue;
        }
        let quantified = chars.get(at + 1).is_some_and(|next| matches!(next, '+' | '*' | '?'));
        match char {
            '(' | '[' => levels.push(false),
            ')' | ']' => {
                let repeated = if levels.len() > 1 { levels.pop().unwrap_or_default() } else { levels[0] };
                if quantified && repeated {
                    return true;
                }
                let around = levels.last_mut().expect("the outermost level stays");
                *around |= quantified || (char == ')' && repeated);
            }
            _ => {}
        }
    }
    false
}

/// The text as FindSecBugs prints it in the message and lists it with the finding: backslashes doubled and line feeds written as `\n`.
fn shown(text: &str) -> String {
    text.replace('\\', "\\\\").replace('\n', "\\n")
}

fn compiles(context: &Context, node: Node) -> bool {
    let Some(call) = context.resolver.resolve_call(node) else { return false };
    let single = call.method.parameters.len() == 1 && call.method.parameters[0].erased().name() == "java.lang.String";
    let named = match call.declaring.as_str() {
        "java.util.regex.Pattern" => call.method.name == "compile" && call.method.is_static,
        "java.lang.String" => call.method.name == "matches" && !call.method.is_static,
        _ => false,
    };
    single && named
}

/// Reports the constant regular expressions of a file that FindSecBugs flags.
pub fn redos(context: &Context) {
    if !context.wants(PATTERNS) || !context.file.text.contains("Pattern") && !context.file.text.contains("matches") {
        return;
    }
    let mut seen = HashSet::new();
    walk(context.file.tree.root_node(), |node| {
        if node.kind() != "method_invocation" || !compiles(context, node) {
            return;
        }
        let argument = node.child_by_field_name("arguments").and_then(|arguments| arguments.named_children(&mut arguments.walk()).find(|part| !part.kind().ends_with("comment")));
        let Some(Held::Text(text)) = argument.map(|argument| held(context, argument)) else { return };
        if !vulnerable(&text) {
            return;
        }
        let line = super::lines::line(context, node);
        for label in place::methods(context, node) {
            if seen.insert((line, label.clone())) {
                let message = format!("The regular expression \"{}\" is vulnerable to a denial of service attack (ReDOS)", shown(&text));
                context.report_listed("REDOS", node, line, message, place::function(&label), 2, vec![shown(&text)]);
            }
        }
    });
}
