//! `react-x/refs`: `ref.current` read or written while a component or hook renders, through the functions render
//! calls, and refs handed to functions during render.
mod facts;
mod guards;
mod resolver;

use super::components::{components, hint, hooks, is_hook_call, rets};
use super::{find_parent, is_function, is_identifier};
use crate::typescript::rules::Context;
use crate::typescript::rules::react_x::{callee_name, unwrap};
use crate::typescript::rules::support::view::Node;
use facts::{Facts, Site};
use guards::{after_terminating_guard, in_null_branch, is_guard_test};
use oxc_semantic::SymbolId;
use resolver::Resolver;
use std::collections::{HashMap, HashSet};

pub const RULE: &str = "react-x/refs";

const SYNC_ARRAY_CALLBACKS: [&str; 13] = [
    "every",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "flatMap",
    "forEach",
    "map",
    "reduce",
    "reduceRight",
    "some",
    "sort",
];
const DUPLICATE: &str = "Ref is initialized more than once during render. Only a single 'if (ref.current == null)' initialization is allowed; move \
                         any additional initialization into an effect or event handler.";
const READ: &str = "Cannot access refs during render.";
const PASS: &str = "Passing a ref to a function may read its value during render.";
const WRITE: &str = "Cannot update ref during render.";

struct Boundaries<'v> {
    nodes: Vec<Node<'v>>,
    /// Per boundary, the functions render reaches from it.
    reached: HashMap<u32, HashSet<u32>>,
}

impl<'v> Boundaries<'v> {
    /// `findBoundary`: the closest component or hook strictly around the node.
    fn around(&self, node: Node<'v>) -> Option<Node<'v>> {
        find_parent(node, |candidate| {
            is_function(candidate) && self.nodes.contains(&candidate)
        })
    }

    /// `getBoundaryOf`.
    fn of(&self, function: Node<'v>) -> Option<Node<'v>> {
        if self.nodes.contains(&function) {
            Some(function)
        } else {
            self.around(function)
        }
    }

    /// `isReachedDuringRender`: every function between the node and the boundary is one render calls.
    fn reached(&self, node: Node, boundary: Node) -> bool {
        let Some(reached) = self.reached.get(&boundary.index) else {
            return false;
        };
        for current in node.ancestors() {
            if current == boundary {
                return true;
            }
            if is_function(current) && !reached.contains(&current.index) {
                return false;
            }
        }
        false
    }
}

/// `getSynchronousCallbackIndexes`.
fn sync_callbacks(call: Node) -> &'static [usize] {
    let Some(name) = callee_name(call) else { return &[] };
    let member = call
        .node("callee")
        .map(unwrap)
        .is_some_and(|callee| callee.is("MemberExpression"));
    if member && SYNC_ARRAY_CALLBACKS.contains(&name.as_str()) {
        return &[0];
    }
    match name.as_str() {
        "useMemo" | "useState" => &[0],
        "useReducer" => &[0, 2],
        _ => &[],
    }
}

/// `inferCallGraph` and `collectReachableFunctions`.
fn reachability<'v>(boundaries: &mut Boundaries<'v>, calls: &[Site<'v>], resolver: &Resolver<'_, 'v>) {
    let mut graph: HashMap<u32, HashMap<u32, Vec<u32>>> = HashMap::new();
    for edge in calls {
        let Some(boundary) = boundaries.of(edge.caller) else {
            continue;
        };
        let position = i64::from(edge.node.start());
        let arguments = edge.node.list("arguments");
        let mut targets = vec![
            edge.node
                .node("callee")
                .and_then(|callee| resolver.callable(callee, position)),
        ];
        for index in sync_callbacks(edge.node) {
            let argument = arguments
                .get(*index)
                .copied()
                .flatten()
                .filter(|argument| !argument.is("SpreadElement"));
            targets.push(argument.and_then(|argument| resolver.callable(argument, position)));
        }
        for target in targets.into_iter().flatten() {
            if boundaries.around(target) == Some(boundary) {
                graph
                    .entry(boundary.index)
                    .or_default()
                    .entry(edge.caller.index)
                    .or_default()
                    .push(target.index);
            }
        }
    }
    for boundary in &boundaries.nodes {
        let mut reached = HashSet::from([boundary.index]);
        let mut queue = vec![boundary.index];
        if let Some(hosts) = graph.get(&boundary.index) {
            while let Some(host) = queue.pop() {
                for target in hosts.get(&host).into_iter().flatten() {
                    if reached.insert(*target) {
                        queue.push(*target);
                    }
                }
            }
        }
        boundaries.reached.insert(boundary.index, reached);
    }
}

/// `inferRefViolations`.
fn ref_violations<'v>(
    facts: &Facts<'v>,
    boundaries: &Boundaries<'v>,
    resolver: &Resolver<'_, 'v>,
    found: &mut Vec<(Node<'v>, &'static str)>,
) {
    let mut initialized: HashMap<u32, Vec<SymbolId>> = HashMap::new();
    let mut accesses: Vec<_> = facts.accesses.iter().collect();
    accesses.sort_by_key(|access| access.node.start());
    for access in accesses {
        let Some(target) = resolver.ref_target(access.node) else {
            continue;
        };
        let Some(boundary) = boundaries
            .of(access.function)
            .filter(|boundary| boundaries.reached(access.node, *boundary))
        else {
            continue;
        };
        let mut lazy = false;
        if let Some(identity) = target {
            if is_guard_test(resolver, access.node, identity) {
                continue;
            }
            match in_null_branch(resolver, access.node, identity) {
                Some(true) if access.initialization => lazy = true,
                Some(false) if !access.write => continue,
                Some(_) => {}
                None => lazy = access.initialization && after_terminating_guard(resolver, access.node, identity),
            }
            if lazy {
                let done = initialized.entry(boundary.index).or_default();
                if done.contains(&identity) {
                    found.push((access.node, DUPLICATE));
                } else {
                    done.push(identity);
                }
                continue;
            }
        }
        found.push((access.node, if access.write { WRITE } else { READ }));
    }
}

/// `getPassSiteCalleeName`.
fn pass_callee_name(callee: Node) -> Option<String> {
    if is_identifier(callee, None) {
        return callee.name().map(|name| name.into_owned());
    }
    let property = callee.node("property").filter(|property| {
        callee.is("MemberExpression") && !callee.flag("computed") && is_identifier(*property, None)
    })?;
    property.name().map(|name| name.into_owned())
}

/// Not in eslint-react: a function of the file that returns a function, which reads the ref when it runs, not
/// while render calls the outer one.
fn returns_function(function: Option<Node>) -> bool {
    function.is_some_and(|function| {
        let returned = rets(function);
        !returned.is_empty() && returned.into_iter().all(|value| is_function(unwrap(value)))
    })
}

/// `inferRefPassViolations`.
fn pass_violations<'v>(
    facts: &Facts<'v>,
    boundaries: &Boundaries<'v>,
    resolver: &Resolver<'_, 'v>,
    found: &mut Vec<(Node<'v>, &'static str)>,
) {
    for site in &facts.passes {
        let node = site.node;
        if !boundaries
            .of(site.caller)
            .is_some_and(|boundary| boundaries.reached(node, boundary))
        {
            continue;
        }
        let tagged = node.is("TaggedTemplateExpression");
        let Some(callee) = node.node(if tagged { "tag" } else { "callee" }).map(unwrap) else {
            continue;
        };
        let name = pass_callee_name(callee);
        if node.is("CallExpression") && is_hook_call(node) {
            continue;
        }
        let position = i64::from(node.start());
        let merge = name.as_deref() == Some("mergeRefs")
            || (callee.is("Identifier")
                && resolver.variable(callee).is_some_and(|symbol| {
                    resolver
                        .scopes
                        .name(resolver.alias_target(symbol, position, &mut Vec::new()))
                        == "mergeRefs"
                }));
        if merge || (name.as_deref() == Some("render") && callee.is("MemberExpression")) {
            continue;
        }
        let arguments = if tagged {
            node.node("quasi")
                .map(|quasi| quasi.nodes("expressions"))
                .unwrap_or_default()
        } else {
            node.nodes("arguments")
        };
        for argument in arguments.into_iter().filter(|argument| !argument.is("SpreadElement")) {
            let value = unwrap(argument);
            if !is_identifier(value, None) {
                continue;
            }
            let held = resolver
                .variable(value)
                .and_then(|symbol| resolver.resolve_ref(symbol, i64::from(value.start()), &mut Vec::new()));
            if held.is_some_and(|held| !resolver.is_token(held))
                && !returns_function(resolver.callable(callee, position))
            {
                found.push((value, PASS));
            }
        }
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut nodes = components(context, hint::DEFAULT);
    for hook in hooks(context) {
        if !nodes.contains(&hook) {
            nodes.push(hook);
        }
    }
    let facts = facts::collect(view);
    let resolver = Resolver::of(context, scopes, &facts);
    let mut boundaries = Boundaries {
        nodes,
        reached: HashMap::new(),
    };
    reachability(&mut boundaries, &facts.calls, &resolver);
    let mut found = Vec::new();
    ref_violations(&facts, &boundaries, &resolver, &mut found);
    pass_violations(&facts, &boundaries, &resolver, &mut found);
    for (node, message) in found {
        context.report_range(RULE, node.start(), Some(node.end()), message.to_string());
    }
}
