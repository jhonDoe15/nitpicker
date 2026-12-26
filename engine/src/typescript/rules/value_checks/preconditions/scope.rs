//! Whether a name in a message is a value in scope at the check.
use crate::typescript::rules::support::nodes::is_hook_name;
use crate::typescript::rules::support::scope::{DefKind, ScopeKind, Scopes};
use crate::typescript::rules::support::view::Node;
use crate::typescript::strings::is_space;
use fancy_regex::Regex;
use std::sync::LazyLock;

const SPACE: &str = r"[\t\n\x0B\x0C\r \x{a0}\x{1680}\x{2000}-\x{200a}\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}\x{feff}]";

static SUBJECT: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let word = "(?![a-z0-9_])";
    let pattern = format!(
        "(?i)^[`'\"]?([a-z_$][a-z0-9_$]*)[`'\"]?SP+(?:must|should|is|are|was|cannot|can't|can not|may not|has|have|required|needs|not){word}"
    );
    Regex::new(&pattern.replace("SP", SPACE)).ok()
});

fn subject_word(message: &str) -> Option<String> {
    let trimmed = message.trim_matches(is_space);
    let found = SUBJECT.as_ref()?.captures(trimmed).ok().flatten()?;
    found.get(1).map(|word| word.as_str().to_string())
}

fn lower_first(word: &str) -> String {
    let mut characters = word.chars();
    match characters.next() {
        Some(first) => first.to_lowercase().chain(characters).collect(),
        None => String::new(),
    }
}

fn is_local_value(scopes: &Scopes, at: Node, name: &str) -> bool {
    let Some(symbol) = scopes.variable_by_name(name, at.start()) else {
        return false;
    };
    let Some(definition) = scopes.defs(symbol).into_iter().next() else {
        return false;
    };
    if definition.kind == DefKind::Parameter {
        return true;
    }
    if definition.kind != DefKind::Variable {
        return false;
    }
    let Some((kind, block)) = scopes.scope_of(symbol) else {
        return false;
    };
    if kind == ScopeKind::Function {
        return true;
    }
    let variable_scope = std::iter::once(block).chain(block.ancestors()).find(|each| {
        matches!(
            each.kind(),
            "FunctionDeclaration"
                | "FunctionExpression"
                | "ArrowFunctionExpression"
                | "Program"
                | "StaticBlock"
                | "TSModuleDeclaration"
        )
    });
    variable_scope.is_some_and(|found| {
        matches!(
            found.kind(),
            "FunctionDeclaration" | "FunctionExpression" | "ArrowFunctionExpression"
        )
    })
}

fn is_member(at: Node, name: &str) -> bool {
    at.ancestors().any(|each| {
        each.is("ClassBody")
            && each.nodes("body").iter().any(|member| {
                member
                    .node("key")
                    .is_some_and(|key| key.is("Identifier") && key.name().as_deref() == Some(name))
            })
    })
}

pub fn named_in_scope(scopes: &Scopes, at: Node, message: &str) -> Option<String> {
    let word = subject_word(message)?;
    [word.clone(), lower_first(&word)]
        .into_iter()
        .find(|name| !is_hook_name(name) && (is_local_value(scopes, at, name) || is_member(at, name)))
}
