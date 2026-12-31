//! The places of one file that implement a type they name.
use crate::typescript::rules::effects::callees::declarations::unwrapped;
use crate::typescript::rules::effects::flow::is_function_like;
use crate::typescript::rules::effects::views::At;
use crate::typescript::types::tables::kind as k;

/// A place that implements the type it names.
pub struct Implementer {
    /// The depth in the file's tree and the place in its breadth-first walk.
    pub depth: usize,
    pub place: usize,
    pub word: Option<String>,
    pub name: String,
    pub node: String,
}

fn returned_objects(function: &At) -> Vec<(At, At)> {
    let (Some(body), Some(written)) = (function.child("body"), function.child("type")) else {
        return Vec::new();
    };
    let Some(name) = written.child("typeName").filter(|_| written.is(k::TYPE_REFERENCE)) else {
        return Vec::new();
    };
    let returned: Vec<At> = if body.is(k::BLOCK) {
        body.listed("statements")
            .into_iter()
            .filter(|statement| statement.is(k::RETURN_STATEMENT))
            .filter_map(|statement| statement.child("expression"))
            .collect()
    } else {
        vec![body]
    };
    returned
        .iter()
        .map(unwrapped)
        .filter(|object| object.is(k::OBJECT_LITERAL_EXPRESSION))
        .map(|object| (name.clone(), object))
        .collect()
}

fn implemented_types(node: &At) -> Vec<(At, At)> {
    let kind = node.kind();
    if (kind == k::CLASS_DECLARATION || kind == k::CLASS_EXPRESSION)
        && node.table.has_list(node.index, "heritageClauses")
    {
        let clauses = node.listed("heritageClauses");
        return clauses
            .iter()
            .flat_map(|clause| clause.listed("types"))
            .filter_map(|each| each.child("expression").or_else(|| each.child("typeName")))
            .map(|expression| (expression, node.clone()))
            .collect();
    }
    if kind == k::VARIABLE_DECLARATION {
        let Some(written) = node.child("type").filter(|written| written.is(k::TYPE_REFERENCE)) else {
            return Vec::new();
        };
        let value = node
            .child("initializer")
            .map(|initializer| unwrapped(&initializer))
            .filter(|value| value.is(k::OBJECT_LITERAL_EXPRESSION));
        return value
            .into_iter()
            .filter_map(|value| Some((written.child("typeName")?, value)))
            .collect();
    }
    if is_function_like(kind) {
        returned_objects(node)
    } else {
        Vec::new()
    }
}

/// The last identifier of a written name, which its symbol is declared or imported under.
fn last_word(name: &At) -> Option<String> {
    name.identifier()
        .or_else(|| name.child("name")?.identifier())
        .or_else(|| name.child("right")?.identifier())
}

/// The implementers of a file, breadth first.
pub fn implementers_in(root: At) -> Vec<Implementer> {
    let mut found = Vec::new();
    let mut level = vec![root];
    let mut depth = 0;
    while !level.is_empty() {
        let mut next = Vec::new();
        for node in &level {
            for (name, implementation) in implemented_types(node) {
                found.push(Implementer {
                    depth,
                    place: found.len(),
                    word: last_word(&name),
                    name: name.handle(),
                    node: implementation.handle(),
                });
            }
            next.extend(node.children());
        }
        level = next;
        depth += 1;
    }
    found
}
