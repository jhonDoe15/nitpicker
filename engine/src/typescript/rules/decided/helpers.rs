//! `predicate-calls.mts`: a call of a same-file module function that only returns a side-effect-free expression
//! is read as that expression, its parameters bound to the arguments, through at most 2 levels.
use super::built::{Built, Helper, Range, any, rebuilt, to_built};
use super::scan::{Scan, inside};
use crate::typescript::rules::logic_terms::purity::is_side_effect_free;
use crate::typescript::rules::support::scope::{DefKind, ScopeKind};
use crate::typescript::rules::support::view::Node;
use std::collections::HashMap;
use std::rc::Rc;

struct Definition<'s> {
    name: String,
    params: Vec<String>,
    body: Node<'s>,
}

fn function_value(init: Option<Node>) -> Option<Node> {
    init.filter(|init| init.is("ArrowFunctionExpression") || init.is("FunctionExpression"))
}

/// `soleReturnedValue` of a function that is neither async nor a generator.
fn returned_expression(function: Node) -> Option<Node> {
    if function.flag("async") || function.flag("generator") {
        return None;
    }
    let body = function.node("body")?;
    if !body.is("BlockStatement") {
        return Some(body);
    }
    match body.nodes("body").as_slice() {
        [only] if only.is("ReturnStatement") => only.node("argument"),
        _ => None,
    }
}

fn parameter_names(function: Node) -> Option<Vec<String>> {
    let params = function.list("params");
    let names: Vec<String> = params
        .iter()
        .flatten()
        .filter(|param| param.is("Identifier"))
        .filter_map(|param| param.name().map(|name| name.into_owned()))
        .collect();
    let mut unique = names.clone();
    unique.sort();
    unique.dedup();
    (names.len() == params.len() && unique.len() == names.len()).then_some(names)
}

fn substituted(body: &Built, params: &[String], args: &[Built]) -> Built {
    let bindings: HashMap<&str, &Built> = params.iter().map(String::as_str).zip(args.iter()).collect();
    rebuilt(body, &mut |node, children| {
        let bound = if node.kind() == "name" {
            node.value().and_then(|name| bindings.get(name))
        } else {
            None
        };
        match bound {
            Some(argument) => (*argument).clone(),
            None => node.with_children(children),
        }
    })
}

fn tagged(mut base: Built, range: Option<Range>, name: &str, text: &str) -> Built {
    base.range = range;
    base.helper = Some(Rc::new(Helper {
        name: name.to_string(),
        text: text.to_string(),
    }));
    base
}

fn has_named_atom(root: &Built) -> bool {
    any(root, &|node| {
        node.kind() == "name" && node.value().is_some_and(|value| value.starts_with('#'))
    })
}

impl<'s> Scan<'s, '_> {
    /// `functionOf`: the function a module-level variable with one definition is declared as.
    fn function_of(&self, name: &str, offset: u32) -> Option<Node<'s>> {
        let symbol = self.scopes.variable_by_name(name, offset)?;
        let defs = self.scopes.defs(symbol);
        let [definition] = defs.as_slice() else { return None };
        let (scope, _) = self.scopes.scope_of(symbol)?;
        if !matches!(scope, ScopeKind::Module | ScopeKind::Global) {
            return None;
        }
        match definition.kind {
            DefKind::FunctionName => Some(definition.node).filter(|node| node.is("FunctionDeclaration")),
            DefKind::Variable => {
                let is_const = definition
                    .node
                    .parent()
                    .and_then(|declaration| declaration.text("kind"))
                    .as_deref()
                    == Some("const");
                if is_const {
                    function_value(definition.node.node("init"))
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// `readsOnlyKnown`: every name the function reads from outside it is the one visible at the call site.
    fn reads_only_known(&self, function: Node<'s>, site: u32) -> bool {
        let own_name = function.node("id").map(|id| id.start());
        let is_inside = |offset: u32| function.start() <= offset && offset < function.end() && Some(offset) != own_name;
        function
            .subtree()
            .filter(|node| node.is("Identifier"))
            .all(|identifier| {
                let Some(symbol) = self.scopes.referenced(identifier) else {
                    return true;
                };
                let defs = self.scopes.defs(symbol);
                if defs.is_empty() || defs.iter().any(|definition| is_inside(definition.name.start())) {
                    return true;
                }
                let name = self.scopes.name(symbol).to_string();
                self.scopes.variable_by_name(&name, site) == Some(symbol)
            })
    }

    fn helper_of(&self, call: Node<'s>, site: u32) -> Option<Definition<'s>> {
        let callee = call.node("callee").filter(|callee| callee.is("Identifier"))?;
        if call.flag("optional") {
            return None;
        }
        let name = callee.name()?.into_owned();
        let function = self.function_of(&name, call.start())?;
        let body = returned_expression(function)?;
        let params = parameter_names(function)?;
        let closed = params.len() == call.list("arguments").len() && self.reads_only_known(function, site);
        closed.then_some(Definition { name, params, body })
    }

    fn build(&self, node: Node<'s>, typed: bool) -> Built {
        if typed {
            self.base_term(node)
        } else {
            to_built(node, self.file.text)
        }
    }

    /// `withInner`: the helper's body with the calls of helpers in it expanded.
    fn with_inner(&self, helper: &Definition<'s>, site: u32, typed: bool) -> Built {
        let calls = inside(helper.body).into_iter().filter(|node| node.is("CallExpression"));
        let inner: HashMap<Range, Definition<'s>> = calls
            .filter_map(|call| {
                self.helper_of(call, site)
                    .map(|found| ((call.start(), call.end()), found))
            })
            .collect();
        rebuilt(&self.build(helper.body, typed), &mut |node, children| {
            let found = if node.kind() == "call" {
                node.range.and_then(|range| inner.get(&range))
            } else {
                None
            };
            let Some(found) = found else {
                return node.with_children(children);
            };
            let expanded = substituted(
                &self.build(found.body, typed),
                &found.params,
                children.get(1..).unwrap_or_default(),
            );
            tagged(expanded, node.range, &found.name, self.text(found.body))
        })
    }

    fn expanded_call(&self, call: Node<'s>, node: &Built, typed: bool) -> Option<Built> {
        let helper = self.helper_of(call, call.start())?;
        let body = self.with_inner(&helper, call.start(), typed);
        if has_named_atom(&body) {
            return None;
        }
        let args = node.children.get(1..).unwrap_or_default();
        let expanded = substituted(&body, &helper.params, args);
        let pure = is_side_effect_free(&expanded.term(), false)
            && args.iter().all(|arg| is_side_effect_free(&arg.term(), false));
        pure.then(|| tagged(expanded, node.range, &helper.name, self.text(helper.body)))
    }

    /// `withPredicateCalls`: `built` (made from `root`, typed or not) with each helper call expanded.
    pub fn with_predicate_calls(&self, built: Built, root: Node<'s>, typed: bool) -> Built {
        let calls: HashMap<Range, Node<'s>> = inside(root)
            .into_iter()
            .filter(|node| node.is("CallExpression"))
            .map(|node| ((node.start(), node.end()), node))
            .collect();
        if calls.is_empty() {
            return built;
        }
        rebuilt(&built, &mut |node, children| {
            let rebuilt = node.with_children(children);
            let call = if node.kind() == "call" {
                node.range.and_then(|range| calls.get(&range))
            } else {
                None
            };
            match call {
                Some(call) => self.expanded_call(*call, &rebuilt, typed).unwrap_or(rebuilt),
                None => rebuilt,
            }
        })
    }
}
