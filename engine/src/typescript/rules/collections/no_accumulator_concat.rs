//! `no-accumulator-concat`: `concat` onto the accumulator array on every step of `reduce` or of a loop copies it
//! each time, so the work grows with the square of the list.
use super::copies::accumulator_copy;
use super::fixes::reduce::Facts as Fixing;
use super::loops::{Site, enclosing_loop};
use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_work::text_of;
use crate::typescript::rules::support::declared::Module;
use crate::typescript::rules::support::fixes::{Fixes, Suggestion};
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::rules::value_collections::costly_forms::scans::fixed::{
    iterates_fixed_list, only_fixed_repeats,
};
use crate::typescript::rules::value_collections::growing_copies::copies::{
    collection_copy, field_start, joined_bytes, property_concat,
};
use std::cell::RefCell;
use std::path::Path;

const RULE: &str = "no-accumulator-concat";
const CONCAT: &str = "Concatenating onto the accumulator copies it on every step, so the work grows with the square of the list. Build the result in one pass (`flatMap`, `Object.fromEntries(items.map(...))`, `Object.groupBy`), or push into an array created before the loop. An exception fits only when the list is always tiny.";

fn copy_message(copy: &str) -> String {
    format!(
        "Copying the accumulator with `{copy}` on every step of `reduce` makes the work grow with the square of the \
         list. Build the \
         result in one pass (`flatMap`, `Object.fromEntries(items.map(...))`, `Object.groupBy`), or change a fresh accumulator created \
         for this `reduce` in place and return it. An exception fits only when the list is always tiny."
    )
}

fn loop_concat(name: &str) -> String {
    format!(
        "This loop copies `{name}` with `concat` on every pass, so the work grows with the square of the list. Build \
         the result in one \
         pass (`flatMap`, `Object.fromEntries(items.map(...))`), or push into an array created before the loop. An exception fits only \
         when the list is always tiny."
    )
}

fn bytes_message(name: &str) -> String {
    format!(
        "`Buffer.concat` copies all of `{name}` again for every chunk, so the work grows with the square of the data. Collect the \
         chunks in an array and join them once at the end. An exception fits only when the data is always tiny."
    )
}

fn collection_message(name: &str, copy: &str) -> String {
    format!(
        "This loop copies `{name}` with `{copy}` on every pass, so the work grows with the square of the list. Create \
         it once before the loop and change it in place. An exception fits only when the list is always tiny."
    )
}

struct Facts<'c, 'a, 's> {
    module: Module<'c, 'a, 's>,
    types: &'c RefCell<Types>,
    text: &'c str,
}

fn is_function_expression(node: Node) -> bool {
    matches!(node.kind(), "ArrowFunctionExpression" | "FunctionExpression")
}

fn reducer_of(call: Node) -> Option<Node> {
    let callback = *call.nodes("arguments").first()?;
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    let method = callee.node("property")?.name()?;
    let first = callback.nodes("params").first().copied();
    let reduces = matches!(method.as_ref(), "reduce" | "reduceRight");
    (reduces && is_function_expression(callback) && first.is_some_and(|first| first.is("Identifier")))
        .then_some(callback)
}

fn is_concat_of(value: Node, name: &str) -> bool {
    let callee = if value.is("CallExpression") {
        value.node("callee")
    } else {
        None
    };
    callee.is_some_and(|callee| {
        callee.is("MemberExpression")
            && callee
                .node("object")
                .is_some_and(|object| object.is("Identifier") && object.name().is_some_and(|found| found == name))
            && callee
                .node("property")
                .and_then(|property| property.name())
                .is_some_and(|property| property == "concat")
    })
}

fn enclosing_reducer(node: Node) -> Option<Node> {
    node.ancestors().find(|ancestor| {
        is_function_expression(*ancestor)
            && ancestor
                .parent()
                .filter(|call| call.is("CallExpression"))
                .and_then(reducer_of)
                == Some(*ancestor)
    })
}

/// What `reduce` starts the accumulator with.
fn reduce_start(reducer: Node) -> Option<Node> {
    reducer.parent()?.list("arguments").get(1).copied().flatten()
}

impl<'s> Facts<'_, '_, 's> {
    fn text_of(&self, node: Node) -> String {
        text_of(self.text, node).to_string()
    }

    /// Whether the value is an array; `start` is what it starts as, which decides where no types are known.
    fn is_array_value(&self, node: Node, start: Option<Node>) -> Option<bool> {
        let mut types = self.types.borrow_mut();
        if !types.asks_types() {
            return Some(start.is_some_and(|start| start.is("ArrayExpression")));
        }
        types.holds_only_arrays(node.start(), node.end())
    }

    fn reduce_concat(&self, call: Node) -> Option<bool> {
        let object = call
            .node("callee")
            .filter(|callee| callee.is("MemberExpression"))
            .and_then(|callee| callee.node("object"));
        let Some(object) = object.filter(|object| object.is("Identifier")) else {
            return Some(false);
        };
        let Some(reducer) = enclosing_reducer(call) else {
            return Some(false);
        };
        let accumulator = reducer.nodes("params").first().and_then(Node::name);
        match accumulator {
            Some(name) if is_concat_of(call, &name) => self.is_array_value(object, reduce_start(reducer)),
            _ => Some(false),
        }
    }

    fn reduce_hit(&self, call: Node<'s>) -> Option<Option<String>> {
        if enclosing_reducer(call).is_some_and(|reducer| iterates_fixed_list(&self.module, reducer)) {
            return Some(None);
        }
        if self.reduce_concat(call)? {
            return Some(Some(CONCAT.to_string()));
        }
        let reducer = enclosing_reducer(call);
        let Some(found) = reducer.and_then(|reducer| accumulator_copy(call, reducer)) else {
            return Some(joined_bytes(&self.module, self.text, call).map(|name| bytes_message(&name)));
        };
        let holds = !found.needs_array || self.is_array_value(found.receiver, reducer.and_then(reduce_start))?;
        Some(holds.then(|| copy_message(&found.copy)))
    }

    fn outside_definition(&self, target: Node, site: &Site) -> bool {
        let definition = self
            .module
            .variable_named(target)
            .and_then(|symbol| self.module.defs(symbol).into_iter().next());
        definition.is_some_and(|definition| !site.node().contains(definition.name))
    }

    fn loop_copy(&self, assignment: Node<'s>) -> Option<Option<String>> {
        let (Some(left), Some(right)) = (assignment.node("left"), assignment.node("right")) else {
            return Some(None);
        };
        if let Some(member) = property_concat(&self.module, self.text, assignment) {
            return Some(
                self.is_array_value(member, field_start(member))?
                    .then(|| self.text_of(member)),
            );
        }
        let name = left.name().filter(|_| left.is("Identifier"));
        let Some(name) = name.filter(|name| {
            assignment.text("operator").is_some_and(|operator| operator == "=") && is_concat_of(right, name)
        }) else {
            return Some(None);
        };
        let Some(site) = enclosing_loop(assignment, self.types)? else {
            return Some(None);
        };
        let declared = self
            .module
            .variable_named(left)
            .and_then(|symbol| self.module.defs(symbol).into_iter().next());
        let fixed = declared
            .as_ref()
            .is_some_and(|definition| only_fixed_repeats(&self.module, assignment, definition.name));
        if !self.outside_definition(left, &site) || fixed {
            return Some(None);
        }
        let start = declared.filter(|definition| definition.kind == DefKind::Variable);
        let start = start.and_then(|definition| definition.node.node("init"));
        Some(self.is_array_value(left, start)?.then(|| name.into_owned()))
    }
}

fn offered(fixing: &Fixing, node: Node, message: &str) -> Fixes {
    if node.is("CallExpression") && message == CONCAT {
        let fix = enclosing_reducer(node).and_then(|reducer| fixing.concat_reduce_fix(reducer));
        return Fixes::fix(fix.into_iter().collect());
    }
    let symbol = node
        .node("left")
        .filter(|left| node.is("AssignmentExpression") && left.is("Identifier"))
        .and_then(|left| fixing.scopes.variable_named(left));
    let edits = symbol.and_then(|symbol| fixing.loop_concat_fix(symbol));
    let suggest = edits.map(|edits| Suggestion {
        message_id: "pushOntoArray".into(),
        data: None,
        edits,
    });
    Fixes {
        fix: Vec::new(),
        suggest: suggest.into_iter().collect(),
    }
}

pub fn check(context: &mut Context) {
    let (Some((view, scopes)), Some(types)) = (context.estree, context.types) else {
        return;
    };
    let facts = Facts {
        module: Module {
            scopes,
            path: Path::new(context.file.path),
            imported: false,
        },
        types,
        text: context.file.text,
    };
    let fixing = Fixing { context, scopes, types };
    let mut found = Vec::new();
    for node in view.nodes() {
        let hit = match node.kind() {
            "CallExpression" => facts.reduce_hit(node),
            "AssignmentExpression" => facts.loop_copy(node).map(|name| name.map(|name| loop_concat(&name))),
            "NewExpression" => Some(
                collection_copy(&facts.module, context.file.text, node)
                    .map(|(name, copy)| collection_message(&name, &copy)),
            ),
            _ => continue,
        };
        let hit = hit.map(|hit| hit.map(|message| (offered(&fixing, node, &message), message)));
        match hit {
            Some(hit) if types.borrow().refused.is_none() => {
                found.extend(hit.map(|(fixes, message)| (node.start(), node.end(), message, fixes)));
            }
            _ => {
                types.borrow_mut().refuse("no type for an accumulator");
                return;
            }
        }
    }
    for (start, end, message, fixes) in found {
        context.report_fixing(RULE, (start, Some(end)), message, &fixes);
    }
}
