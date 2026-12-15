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
//!
//! Hardened (#4047, off with `--spotbugs-exact`): a pattern is dropped when `regexp/no-super-linear-backtracking`,
//! the check behind `BacktrackingRegex`, reads it the same way and finds no quantifier that can trade characters,
//! so a repetition that must consume a separator its inner classes exclude (`(\.[0-9]+)?`, `([a-z]+\.)*`) is not
//! reported. A pattern with syntax Java and JavaScript read differently keeps the verdict above. A `matches` call
//! on a text whose length the method caps at a small constant first is reported at priority 3, and the message
//! says what the fix is: a cap on the input length.
use super::capped::capped;
use crate::engine::source::walk;
use crate::java::spotbugs::hardened;
use crate::typescript::rules::regexp::super_linear;
use crate::java::spotbugs::crypto::values::{Held, held};
use crate::java::spotbugs::{Context, place};
use std::collections::HashMap;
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

/// Escapes after which Java and JavaScript read a different thing (`\p{Alpha}` is a class in Java and the letter
/// `p` in JavaScript); `&&` and a `[` inside a class are class operations only in Java. An inline flag group
/// (`(?i)`, `(?x)`) or an atomic group (`(?>`) changes what classes overlap or how the engine backtracks.
const JAVA_ONLY_ESCAPES: &str = "pPhHvVRXAZzGQENea";

/// Whether JavaScript reads the pattern as Java does, so the backtracking check may judge it.
fn read_alike(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let mut in_class = false;
    let mut at = 0;
    while at < chars.len() {
        match chars[at] {
            '\\' if chars.get(at + 1).is_some_and(|next| JAVA_ONLY_ESCAPES.contains(*next)) => return false,
            '\\' => at += 1,
            '(' if !in_class && chars.get(at + 1) == Some(&'?') && chars.get(at + 2).is_some_and(|next| next.is_ascii_alphabetic() || matches!(next, '-' | '>')) => return false,
            '[' if in_class => return false,
            '[' => in_class = true,
            ']' => in_class = false,
            '&' if in_class && chars.get(at + 1) == Some(&'&') => return false,
            _ => {}
        }
        at += 1;
    }
    true
}

/// Whether the backtracking check finds a quantifier that can trade characters once the whole input must match, as
/// `matches` asks and as a failing `find` costs: the check only reports where a suffix can reject.
fn backtracks(text: &str) -> Option<bool> {
    super_linear(&format!("(?:{text})$"))
}

/// Whether REDOS reports the text: FindSecBugs' verdict, unless hardened and the backtracking check clears it.
pub fn reported(text: &str) -> bool {
    vulnerable(text) && !(hardened() && read_alike(text) && backtracks(text) == Some(false))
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

/// The message and priority: FindSecBugs' when exact; hardened, what the backtracking costs and what bounds it.
fn said(pattern: &str, cap: Option<i64>) -> (String, u8) {
    if !hardened() {
        return (format!("The regular expression \"{pattern}\" is vulnerable to a denial of service attack (ReDOS)"), 2);
    }
    let backtracks = format!("The regular expression \"{pattern}\" backtracks on crafted input: the time grows at least polynomially with the input length");
    match cap {
        Some(cap) => (format!("{backtracks}; the input is capped at {cap} characters before the match, so the worst case stays small (ReDOS)"), 3),
        None => (format!("{backtracks}: cap the input length before the match (ReDOS)"), 2),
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
        if node.kind() != "method_invocation" || !compiles(context, node) {
            return;
        }
        let argument = node.child_by_field_name("arguments").and_then(|arguments| arguments.named_children(&mut arguments.walk()).find(|part| !part.kind().ends_with("comment")));
        let Some(Held::Text(text)) = argument.map(|argument| held(context, argument)) else { return };
        if !reported(&text) {
            return;
        }
        let line = super::lines::line(context, node);
        let (message, priority) = said(&shown(&text), hardened().then(|| capped(context, node)).flatten());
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
        context.report_listed("REDOS", node, line, message, place::function(&label), priority, vec![listed]);
    }
}

#[cfg(test)]
mod tests {
    use super::{backtracks, read_alike};

    #[test]
    fn javascript_judges_only_the_syntax_it_reads_as_java_does() {
        assert!(read_alike(r"^([a-z.]+\.)+[a-z]+$"));
        assert!(read_alike("(a&&b+)+"));
        assert!(!read_alike(r"(\p{Alpha}+)+"));
        assert!(!read_alike("([a-z[0-9]]+)+"));
        assert!(!read_alike("([a-z&&[^q]]+)+"));
        assert!(!read_alike("(?i)([a-z]+[A-Z]+)+"));
        assert!(!read_alike("(?>[a-z]+)+"));
        assert!(read_alike("(?:[a-z]+)(?<word>x)(?=y)"));
    }

    #[test]
    fn the_backtracking_check_clears_repetitions_split_by_a_separator_only() {
        for clear in [r"^([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z]{2,}$", r"[0-9]+\.[0-9]+(?:\.[0-9]+)?", "(x[a]+)+", "([a]+)?"] {
            assert_eq!(backtracks(clear), Some(false), "{clear}");
        }
        for ambiguous in [r"^([a-z.]+\.)+[a-z]+$", "^([a-z_]+)*[a-z_.]+$", "([a]+)+", "^(([a-z])+.)+[A-Z]([a-z])+$"] {
            assert_eq!(backtracks(ambiguous), Some(true), "{ambiguous}");
        }
        assert_eq!(backtracks("[a]+)+"), None);
    }
}
