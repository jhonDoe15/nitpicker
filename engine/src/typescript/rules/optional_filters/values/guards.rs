//! `value-guards.mts`: checks of a value the compiler does not carry to the query: a checking helper called with
//! it, a condition outside the callback the query is in, and a condition on what a constant was read from.
use super::Value;
use super::checks::{Checks, Leaving, Test};
use super::origins::ARRAY_FILTER;
use super::paths::{declaration_of, owner_of, plain_text, root_of, source_texts, texts_of};
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::program_index::nodes::callee_name;
use crate::typescript::rules::record_scope::ownership::enclosing_function;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::kind as k;

const OUTCOMES: [&str; 5] = ["err", "error", "errors", "ok", "success"];

fn start(node: &At) -> u32 {
    node.table.start(node.index)
}

fn end(node: &At) -> u32 {
    node.table.end(node.index)
}

fn holds(outer: &At, node: &At) -> bool {
    start(outer) <= start(node) && end(node) <= end(outer)
}

fn any_of(found: &[String], texts: &[String]) -> bool {
    found.iter().any(|text| texts.contains(text))
}

/// The names such as `error` read from the same call as the value.
fn outcomes_beside(declaration: &At) -> Vec<String> {
    let owner = owner_of(declaration);
    let pattern = owner.child("name").filter(|name| {
        declaration.is(k::BINDING_ELEMENT) && owner.is(k::VARIABLE_DECLARATION) && name.is(k::OBJECT_BINDING_PATTERN)
    });
    let names = pattern
        .iter()
        .flat_map(|pattern| pattern.listed("elements"))
        .filter_map(|element| element.child("name"));
    names
        .map(|name| plain_text(&name))
        .filter(|name| OUTCOMES.contains(&name.as_str()))
        .collect()
}

struct Alias {
    texts: Vec<String>,
    from: u32,
}

fn alias_of(types: &mut Types, value: &At, declaration: &At) -> Option<Alias> {
    let owner = Some(owner_of(declaration)).filter(|owner| owner.is(k::VARIABLE_DECLARATION))?;
    let mut texts = source_texts(types, value);
    texts.extend(outcomes_beside(declaration));
    Some(Alias {
        texts,
        from: end(&owner),
    })
}

fn is_filtered(types: &mut Types, rows: &At) -> bool {
    let declaration = if rows.is(k::IDENTIFIER) {
        declaration_of(types, rows)
    } else {
        None
    };
    let kept = declaration
        .filter(|declaration| declaration.is(k::VARIABLE_DECLARATION))
        .and_then(|declaration| declaration.child("initializer"));
    let list = kept.unwrap_or_else(|| rows.clone());
    list.is(k::CALL_EXPRESSION) && callee_name(&list).as_deref() == Some(ARRAY_FILTER)
}

fn is_filtered_item(types: &mut Types, declaration: &At) -> bool {
    let Some(list) = owner_of(declaration).parent().and_then(|parent| parent.parent()) else {
        return false;
    };
    let rows = match list.kind() {
        k::FOR_OF_STATEMENT => list.child("expression"),
        k::CALL_EXPRESSION => list
            .child("expression")
            .filter(|callee| callee.is(k::PROPERTY_ACCESS_EXPRESSION))
            .and_then(|callee| callee.child("expression")),
        _ => None,
    };
    rows.is_some_and(|rows| is_filtered(types, &rows))
}

fn is_checked_by(call: &At, root: &str) -> bool {
    call.listed("arguments")
        .iter()
        .any(|given| plain_text(&root_of(given)) == root)
}

struct Guarded<'a> {
    value: &'a At,
    query: &'a At,
    here: Option<At>,
    own: Vec<String>,
    kept: Vec<String>,
    alias: Option<Alias>,
}

impl Guarded<'_> {
    fn is_after(&self, node: &At) -> bool {
        end(node) <= start(self.query) && enclosing_function(node).is_none_or(|function| holds(&function, self.value))
    }

    fn is_here(&self, node: &At) -> bool {
        match (enclosing_function(node), &self.here) {
            (Some(function), Some(here)) => function.same(here),
            (None, None) => true,
            _ => false,
        }
    }

    fn is_decided_by(&self, types: &mut Types, test: &mut Test) -> bool {
        let on_source = self
            .alias
            .as_ref()
            .is_some_and(|alias| start(&test.condition) >= alias.from && any_of(&test.reads, &alias.texts));
        if on_source || any_of(&test.reads, &self.kept) || any_of(&test.passed, &self.own) {
            return true;
        }
        let unseen = any_of(&test.reads, &self.own)
            && (!self.is_here(&test.condition)
                || start(&test.condition) >= end(self.value)
                || test.leaving(types) == Some(Leaving::Call));
        unseen || any_of(test.answers(types), &self.own)
    }
}

/// `isGuarded`.
pub fn is_guarded(types: &mut Types, value: &Value, query: &At, checks: &mut Checks) -> bool {
    let root = root_of(&value.node);
    let declaration = if root.is(k::IDENTIFIER) {
        declaration_of(types, &root)
    } else {
        None
    };
    if !(root.is(k::IDENTIFIER) || root.is(k::THIS_KEYWORD)) {
        return false;
    }
    if declaration
        .as_ref()
        .is_some_and(|declaration| is_filtered_item(types, declaration))
    {
        return true;
    }
    let guarded = Guarded {
        value: &value.node,
        query,
        here: enclosing_function(&value.node),
        own: texts_of(&value.node),
        kept: value.bound.iter().cloned().collect(),
        alias: declaration.and_then(|declaration| alias_of(types, &value.node, &declaration)),
    };
    let name = plain_text(&root);
    if checks
        .calls
        .iter()
        .any(|call| guarded.is_after(call) && is_checked_by(call, &name))
    {
        return true;
    }
    checks.tests.iter_mut().any(|test| {
        guarded.is_after(&test.condition)
            && (holds(&test.holder, query) || test.leaving(types).is_some())
            && guarded.is_decided_by(types, test)
    })
}
