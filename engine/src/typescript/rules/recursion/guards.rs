//! `recursion/guards/guard-uses.mts`: the shared collections a recursion uses as re-entry guards, and the
//! two rules built on them.
use super::file_calls::{FileFunction, file_calls, is_module_level, is_recursive, method_call};
use crate::typescript::rules::support::nodes::member_root;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

const GUARD_TYPES: [&str; 4] = ["Set", "Map", "WeakSet", "WeakMap"];
const KEYED: [&str; 5] = ["add", "has", "set", "get", "delete"];

pub struct GuardUse<'v> {
    pub guard: String,
    pub method: String,
    pub param: String,
    pub call: Node<'v>,
}

fn is_guard_value(node: Option<Node>) -> bool {
    node.is_some_and(|node| {
        node.is("NewExpression")
            && node
                .node("callee")
                .and_then(|callee| callee.name())
                .is_some_and(|name| GUARD_TYPES.contains(&name.as_ref()))
    })
}

fn field_name(node: Node) -> Option<String> {
    let name = if node.is("VariableDeclarator") {
        let module = node
            .parent()
            .and_then(|declaration| declaration.parent())
            .filter(|statement| is_module_level(Some(*statement)));
        node.node("id")
            .filter(|_| is_guard_value(node.node("init")) && module.is_some())
            .and_then(|id| id.name())
    } else if node.is("PropertyDefinition") {
        node.node("key")
            .filter(|_| is_guard_value(node.node("value")) && !node.flag("computed"))
            .and_then(|key| key.name())
    } else if node.is("AssignmentExpression") {
        let left = node.node("left").filter(|left| {
            left.is("MemberExpression") && left.node("object").is_some_and(|object| object.is("ThisExpression"))
        });
        left.filter(|_| is_guard_value(node.node("right")))
            .and_then(|left| left.node("property"))
            .and_then(|property| property.name())
    } else {
        None
    };
    name.map(Cow::into_owned)
}

/// Names of module-level, class-field and `this.x = new ...` Set/Map guards.
pub fn shared_guards(program: Node) -> HashSet<String> {
    program.descendants().into_iter().filter_map(field_name).collect()
}

/// Calls of add/has/set/get/delete whose first argument is rooted in a parameter of the function.
pub fn keyed_uses<'v>(function: &FileFunction<'v>) -> Vec<GuardUse<'v>> {
    let Some(body) = function.node.node("body") else {
        return Vec::new();
    };
    let mut uses = Vec::new();
    for node in body.descendants() {
        let Some((receiver, method)) = method_call(node) else {
            continue;
        };
        let first = node.list("arguments").into_iter().next().flatten();
        let root = first.and_then(|first| member_root(first).name());
        let Some(param) = root.filter(|root| {
            KEYED.contains(&method.as_str()) && function.params.iter().any(|param| param == root.as_ref())
        }) else {
            continue;
        };
        uses.push(GuardUse {
            guard: receiver,
            method,
            param: param.into_owned(),
            call: node,
        });
    }
    uses
}

/// Names a function reads or writes through `name.x` or `this.name`.
pub fn touched(function: &FileFunction) -> HashSet<String> {
    let Some(body) = function.node.node("body") else {
        return HashSet::new();
    };
    body.descendants()
        .into_iter()
        .filter(|node| node.is("MemberExpression") && !node.flag("computed"))
        .filter_map(|node| {
            let object = node.node("object")?;
            let named = if object.is("ThisExpression") {
                node.node("property")
            } else {
                Some(object)
            };
            named.and_then(|named| named.name()).map(Cow::into_owned)
        })
        .collect()
}

pub mod cache_after_guard_fallback {
    use super::{FileFunction, GuardUse, Node, file_calls, is_recursive, keyed_uses};
    use crate::typescript::rules::Context;

    const RULE: &str = "no-cache-after-guard-fallback";
    const PARTIAL_MARKS: [&str; 5] = ["partial", "incomplete", "provisional", "truncated", "cutshort"];

    /// The nearest `if` whose test holds the call and whose consequent returns.
    fn returns_early<'v>(guard: &GuardUse<'v>) -> Option<Node<'v>> {
        let branch = guard.call.ancestors().find(|node| node.is("IfStatement"))?;
        let in_test = branch
            .node("test")
            .is_some_and(|test| test.descendants().contains(&guard.call));
        let returns = branch
            .node("consequent")
            .is_some_and(|consequent| consequent.descendants().iter().any(|node| node.is("ReturnStatement")));
        (in_test && returns).then_some(branch)
    }

    fn marks_partial(function: &FileFunction) -> bool {
        function.node.descendants().iter().any(|node| {
            node.is("Identifier")
                && node.name().is_some_and(|name| {
                    let lowered = name.to_lowercase();
                    PARTIAL_MARKS.iter().any(|mark| lowered.contains(mark))
                })
        })
    }

    fn finding_of<'a, 'v>(uses: &'a [GuardUse<'v>]) -> Option<(&'a GuardUse<'v>, &'a GuardUse<'v>)> {
        uses.iter()
            .filter(|use_| use_.method == "add" || use_.method == "has")
            .find_map(|guard| {
                let branch = returns_early(guard);
                let write = uses.iter().find(|use_| {
                    use_.method == "set"
                        && use_.guard != guard.guard
                        && use_.param == guard.param
                        && branch.is_some_and(|branch| use_.call.start() > branch.end())
                })?;
                Some((write, guard))
            })
    }

    pub fn check(context: &mut Context) {
        let Some((view, _)) = context.estree else { return };
        let (functions, calls) = file_calls(view.program());
        let mut reports = Vec::new();
        for function in &functions {
            let uses = keyed_uses(function);
            let Some((write, guard)) = finding_of(&uses) else {
                continue;
            };
            if !marks_partial(function) && is_recursive(&calls, &function.key) {
                let message = format!(
                    "'{}' stores this answer although '{}' refuses turns that come back to a value already in progress, so a deeper turn may have returned its fallback and the stored answer may be partial. What the cache holds then depends on which caller asked first. Do not store an answer that a refused turn fed into (or store it marked as partial and compute it again when asked from outside the cycle).",
                    write.guard, guard.guard
                );
                reports.push((write.call.start(), write.call.end(), message));
            }
        }
        for (start, end, message) in reports {
            context.report_range(RULE, start, Some(end), message);
        }
    }
}

pub mod unguarded_recursion_entry {
    use super::{FileFunction, HashMap, HashSet, Node, file_calls, keyed_uses, shared_guards, touched};
    use crate::typescript::rules::Context;
    use crate::typescript::rules::security_values::variable_of;
    use crate::typescript::rules::support::scope::Scopes;

    const RULE: &str = "no-unguarded-recursion-entry";

    fn shares_cycle(calls: &HashMap<String, HashSet<String>>, guarded: &FileFunction, entry: &FileFunction) -> bool {
        let empty = HashSet::new();
        let from_guarded = calls.get(&guarded.key).unwrap_or(&empty);
        let from_entry = calls.get(&entry.key).unwrap_or(&empty);
        if from_entry.contains(&guarded.key) {
            return false;
        }
        from_entry.iter().any(|shared| {
            if *shared == entry.key || !from_guarded.contains(shared) {
                return false;
            }
            let back = reachable(calls, shared);
            back.contains(&guarded.key) && back.contains(&entry.key)
        })
    }

    use super::super::file_calls::reachable;

    /// The identifier a function declared at the top of the file is called by.
    fn declared_name(node: Node<'_>) -> Option<Node<'_>> {
        let top = |node: Option<Node>| node.is_some_and(|node| node.is("Program"));
        if node.is("FunctionDeclaration") {
            return node.node("id").filter(|_| top(node.parent()));
        }
        let declarator = node.parent().filter(|declarator| declarator.is("VariableDeclarator"))?;
        declarator
            .node("id")
            .filter(|id| id.is("Identifier") && top(declarator.parent().and_then(|declaration| declaration.parent())))
    }

    /// `isCalledOnlyBy`: whether every use of the entry is a call in the guarded function.
    fn is_called_only_by<'v>(scopes: &Scopes<'_, 'v>, entry: &FileFunction<'v>, guarded: &FileFunction<'v>) -> bool {
        let Some(name) = declared_name(entry.node) else {
            return false;
        };
        let Some(symbol) = variable_of(scopes, name) else {
            return false;
        };
        let uses: Vec<Node> = scopes
            .references(symbol)
            .into_iter()
            .map(|reference| reference.identifier)
            .filter(|used| *used != name)
            .collect();
        let called = |used: &Node<'v>| {
            used.parent()
                .is_some_and(|call| call.is("CallExpression") && call.node("callee") == Some(*used))
        };
        !uses.is_empty() && uses.iter().all(|used| called(used) && guarded.node.contains(*used))
    }

    pub fn check(context: &mut Context) {
        let Some((view, scopes)) = context.estree else { return };
        let program = view.program();
        let guards = shared_guards(program);
        if guards.is_empty() {
            return;
        }
        let (functions, calls) = file_calls(program);
        let guarded_ones: Vec<(&FileFunction, String)> = functions
            .iter()
            .filter_map(|function| {
                keyed_uses(function)
                    .into_iter()
                    .find(|use_| guards.contains(&use_.guard))
                    .map(|use_| (function, use_.guard))
            })
            .collect();
        let mut reports = Vec::new();
        for entry in &functions {
            let uses = touched(entry);
            let found = guarded_ones.iter().find(|(function, guard)| {
                function.key != entry.key
                    && !uses.contains(guard)
                    && shares_cycle(&calls, function, entry)
                    && !is_called_only_by(scopes, entry, function)
            });
            if let Some((guarded, guard)) = found {
                let message = format!(
                    "'{}' enters the same recursion as '{}' (both call a function that calls them back), but only '{}' checks '{}' before going on. A turn that comes in through '{}' is never refused, so nested input makes each turn redo the whole recursion and the work grows exponentially. Check the same guard in '{}', or route it through '{}'.",
                    entry.name, guarded.name, guarded.name, guard, entry.name, entry.name, guarded.name
                );
                reports.push((entry.node.start(), entry.node.end(), message));
            }
        }
        for (start, end, message) in reports {
            context.report_range(RULE, start, Some(end), message);
        }
    }
}
