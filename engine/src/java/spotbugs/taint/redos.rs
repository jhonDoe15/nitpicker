//! REDOS, rebuilt from what SpotBugs 4.9.8 with FindSecBugs 1.14.0 reports on lab code and on thousands of generated
//! regular expressions: a constant regular expression handed to `Pattern.compile(String)` or `String.matches(String)`
//! (not the overloads with flags, `Pattern.matches`, `replaceAll` or `split`) whose text the check below flags, at
//! priority 2, once per line and method. And the `regexp` of a validation `@Pattern` on a field, at priority 3.
//!
//! The check reads the text character by character, not as a regular expression. A character right after a
//! backslash is skipped, even when that backslash is itself escaped. `(` and `[` open a level; `)` and `]` close the
//! innermost one, whichever character opened it, or the outermost level when none is open. A quantifier is a `+`,
//! `*` or `?` right after the closing character; braces never count. Closing a level with a quantifier reports when
//! something inside that level was closed with a quantifier too, and marks the level around it either way; a level
//! closed by `)` also hands its mark to the level around it. So `([a-z]+)+`, `((a)+)+` and `(([a-z]+))+` report, and
//! `(a+)+`, `([a-z])+`, `[a]+[b]+` and `([a-z]+){2}` do not.
//!
//! Hardened (#4047, off with `--spotbugs-exact`): a pattern is dropped only on closed evidence of linear time: its
//! syntax reads alike in Java and JavaScript (`alike.rs`), it is unambiguous and its site anchored (`shape.rs`: a
//! deterministic Glushkov automaton whose follow edges each have one derivation, as `(?::[A-F]+)*` and `(#[0-9]+;)*`
//! give, and a `matches` call or a leading `^`), and `regexp/no-super-linear-backtracking`, the check behind
//! `BacktrackingRegex`, finds no quantifier that can trade characters within one attempt. Anything short of that
//! keeps the verdict above. A `matches` call on a text whose length the method caps at a small constant first is reported at priority
//! 3, and the message says what the fix is: a cap on the input length.
use super::alike::read_alike;
use super::capped::capped;
use super::shape;
use crate::engine::source::{ancestor, children, named_children, walk};
use crate::java::helpers::{declarators, modifiers};
use crate::java::spotbugs::crypto::values::{Held, held};
use crate::java::spotbugs::hardened;
use crate::java::spotbugs::{Context, place};
use crate::java::types::scope::TYPE_DECLARATIONS;
use crate::typescript::rules::regexp::super_linear;
use std::collections::HashMap;
use tree_sitter::Node;

pub const PATTERNS: &[&str] = &["REDOS"];
const VALIDATIONS: &[&str] = &[
    "javax.validation.constraints.Pattern",
    "jakarta.validation.constraints.Pattern",
];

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
                let repeated = if levels.len() > 1 {
                    levels.pop().unwrap_or_default()
                } else {
                    levels[0]
                };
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

/// Whether the backtracking check finds a quantifier that can trade characters within one attempt once the whole
/// input must match: the check only reports where a suffix can reject. It says nothing of retries from other starts.
fn backtracks(text: &str) -> Option<bool> {
    super_linear(&format!("(?:{text})$"))
}

/// Whether REDOS reports the text: FindSecBugs' verdict, unless hardened and every piece of the module doc's evidence
/// holds. `matched` says the site is a `String.matches` call, anchored at both ends.
pub fn reported(text: &str, matched: bool) -> bool {
    let anchored = matched || shape::anchored(text);
    let linear =
        read_alike(text) && anchored && shape::unambiguous(text) == Some(true) && backtracks(text) == Some(false);
    vulnerable(text) && !(hardened() && linear)
}

/// The text as FindSecBugs prints it in the message and lists it with the finding: backslashes doubled and line feeds
/// written as `\n`.
fn shown(text: &str) -> String {
    text.replace('\\', "\\\\").replace('\n', "\\n")
}

/// Whether the call is one REDOS reads, and if so whether it is `String.matches`.
fn compiles(context: &Context, node: Node) -> Option<bool> {
    let call = context.resolver.resolve_call(node)?;
    let single = call.method.parameters.len() == 1 && call.method.parameters[0].erased().name() == "java.lang.String";
    let named = match call.declaring.as_str() {
        "java.util.regex.Pattern" => call.method.name == "compile" && call.method.is_static,
        "java.lang.String" => call.method.name == "matches" && !call.method.is_static,
        _ => false,
    };
    (single && named).then_some(call.declaring == "java.lang.String")
}

/// The message and priority: FindSecBugs' when exact; hardened, what the backtracking costs and what bounds it.
fn said(pattern: &str, cap: Option<i64>) -> (String, u8) {
    if !hardened() {
        return (
            format!("The regular expression \"{pattern}\" is vulnerable to a denial of service attack (ReDOS)"),
            2,
        );
    }
    let backtracks = format!(
        "The regular expression \"{pattern}\" backtracks on crafted input: the time grows at least polynomially with the input length"
    );
    match cap {
        Some(cap) => (
            format!(
                "{backtracks}; the input is capped at {cap} characters before the match, so the worst case stays small (ReDOS)"
            ),
            3,
        ),
        None => (
            format!("{backtracks}: cap the input length before the match (ReDOS)"),
            2,
        ),
    }
}

/// Reports the constant regular expressions of a file that FindSecBugs flags, once per line and method. Hardened, each
/// call has its own priority, so the line keeps its most urgent call: a capped call must not hide an uncapped one.
pub fn redos(context: &Context) {
    if !context.wants(PATTERNS) || !context.file.text.contains("Pattern") && !context.file.text.contains("matches") {
        return;
    }
    let mut kept: Vec<(Node, usize, String, String, u8, String)> = Vec::new();
    let mut at: HashMap<(usize, String), usize> = HashMap::new();
    walk(context.file.tree.root_node(), |node| {
        let component = node.kind() == "formal_parameter"
            && ancestor(node, TYPE_DECLARATIONS).is_some_and(|holder| holder.kind() == "record_declaration")
            && ancestor(node, &["method_declaration", "constructor_declaration"]).is_none();
        if node.kind() == "field_declaration" || component {
            annotated(context, node);
        }
        let Some(matched) = (node.kind() == "method_invocation")
            .then(|| compiles(context, node))
            .flatten()
        else {
            return;
        };
        let argument = node.child_by_field_name("arguments").and_then(|arguments| {
            arguments
                .named_children(&mut arguments.walk())
                .find(|part| !part.kind().ends_with("comment"))
        });
        let Some(Held::Text(text)) = argument.map(|argument| held(context, argument)) else {
            return;
        };
        if !reported(&text, matched) {
            return;
        }
        let line = super::lines::line(context, node);
        // A cap bounds the cost only when the growth is known: just for a pattern `shape.rs` proves linear. Nothing here
        // proves a polynomial bound, and an exponential pattern behind a 64-character cap still runs for seconds.
        let proven = hardened() && shape::unambiguous(&text) == Some(true);
        let (message, priority) = said(&shown(&text), proven.then(|| capped(context, node)).flatten());
        for label in place::methods(context, node) {
            let finding = (node, line, label.clone(), message.clone(), priority, shown(&text));
            match at.get(&(line, label.clone())) {
                Some(&index) if kept[index].4 > priority => kept[index] = finding,
                Some(_) => {}
                None => {
                    at.insert((line, label), kept.len());
                    kept.push(finding);
                }
            }
        }
    });
    for (node, line, label, message, priority, listed) in kept {
        context.report_listed(
            "REDOS",
            node,
            line,
            message,
            place::function(&label),
            priority,
            vec![listed],
        );
    }
}

/// The `regexp` of the validation `@Pattern` on a field, which the value has to match as a whole. FindSecBugs gives
/// these priority 3 and no line, and names the class in the message where the expression belongs, which is not copied.
fn annotated(context: &Context, field: Node) {
    let Some(modifiers) = modifiers(field) else {
        return;
    };
    let listed = children(modifiers);
    let validates = |annotation: &Node| {
        annotation
            .child_by_field_name("name")
            .and_then(|name| context.resolver.class_name(field, context.text(name)))
            .is_some_and(|name| VALIDATIONS.contains(&name.as_str()))
    };
    let names: Vec<&str> = listed
        .iter()
        .filter(|annotation| validates(annotation))
        .filter_map(|annotation| annotation.child_by_field_name("name"))
        .map(|name| context.text(name))
        .collect();
    if names.iter().enumerate().any(|(at, name)| names[..at].contains(name)) {
        return;
    }
    for annotation in listed {
        let pattern = validates(&annotation);
        let value = annotation
            .child_by_field_name("arguments")
            .into_iter()
            .flat_map(named_children)
            .filter(|pair| pair.kind() == "element_value_pair")
            .find(|pair| {
                pair.child_by_field_name("key")
                    .is_some_and(|key| context.text(key) == "regexp")
            })
            .and_then(|pair| pair.child_by_field_name("value"));
        let Some(Held::Text(text)) = value.filter(|_| pattern).map(|value| held(context, value)) else {
            continue;
        };
        let holder = ancestor(field, TYPE_DECLARATIONS);
        let Some(own) = holder.and_then(|class| context.resolver.scope.names.get(&class.id())) else {
            continue;
        };
        if !reported(&text, true) {
            continue;
        }
        let listed = shown(&text);
        let named = match field.kind() {
            "formal_parameter" => vec![field],
            _ => declarators(field),
        };
        for declarator in named {
            let Some(name) = declarator.child_by_field_name("name") else {
                continue;
            };
            let place = place::member(context, own, context.text(name));
            let (message, _) = said(&listed, None);
            context.report_listed("REDOS", name, 0, message, place, 3, vec![listed.clone()]);
        }
        return;
    }
}

#[cfg(test)]
mod tests {
    use super::backtracks;

    #[test]
    fn the_backtracking_check_clears_repetitions_split_by_a_separator_only() {
        for clear in [
            "^([a-z]{1,8}(?:-[0-9]+)?/)+[A-Z]+$",
            "^[A-F]+(?::[A-F]+)*$",
            "(x[a]+)+",
            "([a]+)?",
        ] {
            assert_eq!(backtracks(clear), Some(false), "{clear}");
        }
        for ambiguous in [
            r"^([a-z.]+\.)+[a-z]+$",
            "^(q[0-9a-z]*)+$",
            "([a]+)+",
            "^(([a-z])+.)+[A-Z]([a-z])+$",
        ] {
            assert_eq!(backtracks(ambiguous), Some(true), "{ambiguous}");
        }
        assert_eq!(backtracks("[a]+)+"), None);
    }
}
