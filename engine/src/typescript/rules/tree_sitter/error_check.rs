//! `require-tree-sitter-error-check`: a file that loads tree-sitter and reads children by position or by field
//! without checking `hasError`, `isError`, `isMissing` or the type "ERROR" in the walking function, a function around
//! it, or a function of this file that calls one of them.
use super::converted::reads_converted_tree;
use super::{is_tree_sitter_binding, source_of};
use crate::typescript::rules::Context;
use crate::typescript::rules::handlers::walk::{enclosing_function, is_function};
use crate::typescript::rules::signatures::name_of;
use crate::typescript::rules::support::declared::Module;
use crate::typescript::rules::support::view::{Node, Value};
use std::collections::{HashMap, HashSet};
use std::path::Path;

const RULE: &str = "require-tree-sitter-error-check";
const MESSAGE: &str = "Parsers that recover from errors put an ERROR node (or a MISSING one) in place of any expected child, and the rest of the tree looks normal. This reads the children by position or by field without checking hasError, isError, isMissing or the type \"ERROR\" here or in a caller of this file. Decide: skip the unit that has an error, or read the error node on purpose.";
const CHECKS: [&str; 3] = ["hasError", "isError", "isMissing"];
const CHILD_LISTS: [&str; 2] = ["children", "namedChildren"];
const MAPPERS: [&str; 2] = ["map", "flatMap"];
const STRUCTURE: [&str; 8] = [
    "children",
    "namedChildren",
    "child",
    "namedChild",
    "firstChild",
    "lastChild",
    "childForFieldName",
    "childrenForFieldName",
];

/// A function by its index, or `None` for the top level of the file.
type Function = Option<u32>;

fn is_check(node: Node) -> bool {
    (node.is("Identifier") && node.name().is_some_and(|name| CHECKS.contains(&name.as_ref())))
        || (node.is("Literal")
            && matches!(node.get("value"), Value::Text(..))
            && node.text("value").as_deref() == Some("ERROR"))
}

fn member_name(node: Node) -> Option<String> {
    if node.flag("computed") {
        None
    } else {
        name_of(node.node("property"))
    }
}

fn is_child_list(node: Node) -> bool {
    node.is("MemberExpression") && member_name(node).is_some_and(|name| CHILD_LISTS.contains(&name.as_str()))
}

fn reads_structure(callback: Option<Node>) -> bool {
    let Some(body) = callback
        .filter(|callback| is_function(*callback))
        .and_then(|callback| callback.node("body"))
    else {
        return false;
    };
    std::iter::once(body).chain(body.subtree()).any(|node| {
        node.is("MemberExpression")
            && (node.flag("computed") || member_name(node).is_some_and(|name| STRUCTURE.contains(&name.as_str())))
    })
}

fn is_child_walk(node: Node) -> bool {
    let Some(parent) = node
        .parent()
        .filter(|parent| parent.is("MemberExpression") && parent.node("object") == Some(node))
    else {
        return false;
    };
    if parent.flag("computed") {
        return !parent
            .parent()
            .is_some_and(|outer| outer.is("MemberExpression") && outer.flag("optional"));
    }
    let Some(call) = parent.parent() else { return false };
    member_name(parent).is_some_and(|name| MAPPERS.contains(&name.as_str()))
        && call.is("CallExpression")
        && reads_structure(call.list("arguments").first().copied().flatten())
}

fn is_chained_lookup(node: Node) -> bool {
    let (Some(callee), Some(parent)) = (node.node("callee"), node.parent()) else {
        return false;
    };
    if !callee.is("MemberExpression") || member_name(callee).as_deref() != Some("childForFieldName") {
        return false;
    }
    let holder = if parent.is("TSNonNullExpression") {
        parent.parent()
    } else {
        Some(parent)
    };
    holder.is_some_and(|holder| {
        holder.is("MemberExpression")
            && !holder.flag("optional")
            && (holder.node("object") == Some(node) || holder.node("object") == Some(parent))
    })
}

fn function_names(function: Node) -> Vec<String> {
    let mut names: Vec<String> = if function.is("FunctionDeclaration") {
        name_of(function.node("id")).into_iter().collect()
    } else {
        Vec::new()
    };
    if let Some(parent) = function.parent() {
        if parent.is("VariableDeclarator") {
            names.extend(name_of(parent.node("id")));
        } else if (parent.is("MethodDefinition") || parent.is("Property")) && !parent.flag("computed") {
            names.extend(name_of(parent.node("key")));
        }
    }
    names
}

fn is_declaration_name(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    if parent.is("FunctionDeclaration") || parent.is("FunctionExpression") || parent.is("VariableDeclarator") {
        return parent.node("id") == Some(node);
    }
    (parent.is("MethodDefinition") || parent.is("PropertyDefinition"))
        && parent.node("key") == Some(node)
        && !parent.flag("computed")
}

struct Facts<'v> {
    checks: Vec<Node<'v>>,
    callers: HashMap<String, HashSet<Function>>,
}

impl<'v> Facts<'v> {
    fn checks_in(&self, function: Function, view: &'v crate::typescript::rules::support::view::View) -> bool {
        match function {
            None => self.checks.iter().any(|check| enclosing_function(*check).is_none()),
            Some(index) => self.checks.iter().any(|check| view.at(index).contains(*check)),
        }
    }

    fn is_handled(&self, start: Function, view: &'v crate::typescript::rules::support::view::View) -> bool {
        let mut pending = vec![start];
        let mut seen = HashSet::new();
        let mut index = 0;
        while index < pending.len() {
            let function = pending[index];
            index += 1;
            if !seen.insert(function) {
                continue;
            }
            if self.checks_in(function, view) {
                return true;
            }
            if let Some(at) = function {
                for name in function_names(view.at(at)) {
                    pending.extend(self.callers.get(&name).into_iter().flatten().copied());
                }
            }
        }
        false
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut facts = Facts {
        checks: Vec::new(),
        callers: HashMap::new(),
    };
    let (mut walks, mut uses) = (Vec::new(), false);
    for node in view.nodes() {
        if node.is("ImportDeclaration") || node.is("ImportExpression") || node.is("CallExpression") {
            uses |= source_of(node).is_some_and(|source| is_tree_sitter_binding(&source));
        }
        if (node.is("Identifier") || node.is("Literal")) && is_check(node) {
            facts.checks.push(node);
        }
        if node.is("Identifier")
            && !is_declaration_name(node)
            && let Some(name) = node.name()
        {
            facts
                .callers
                .entry(name.into_owned())
                .or_default()
                .insert(enclosing_function(node).map(|function| function.index));
        }
        if (node.is("MemberExpression") && is_child_list(node) && is_child_walk(node))
            || (node.is("CallExpression") && is_chained_lookup(node))
        {
            walks.push(node);
        }
    }
    if !uses {
        return;
    }
    let mut reported: HashSet<Function> = HashSet::new();
    let mut found = Vec::new();
    let module = Module {
        scopes,
        path: Path::new(context.file.path),
        imported: false,
    };
    for walk in walks {
        if walk.is("MemberExpression") && reads_converted_tree(module, walk) {
            continue;
        }
        let chain: Vec<Node> = walk.ancestors().filter(|ancestor| is_function(*ancestor)).collect();
        let outer = chain.last().map(|function| function.index);
        if reported.contains(&outer)
            || chain
                .iter()
                .any(|function| facts.is_handled(Some(function.index), view))
        {
            continue;
        }
        if outer.is_none() && facts.checks_in(None, view) {
            continue;
        }
        reported.insert(outer);
        found.push((walk.start(), walk.end()));
    }
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}
