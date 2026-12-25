//! `react-x/static-components`: a component rendered by a name that a call or `new` gives a value during render, as
//! the preset keeps it (`static-components.mts`: only creations by a call or `new` report, at the use).
use super::super::components::{components, hint, is_class_component, is_component_name};
use super::super::{defs_of, find_parent, is_function, variable};
use crate::typescript::rules::Context;
use crate::typescript::rules::react_x::unwrap;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

pub const RULE: &str = "react-x/static-components";

const MESSAGE: &str = "Cannot create components during render. Components created during render will reset their state each time they are \
                       created. Declare components outside of render.";
const DYNAMIC: [&str; 5] = [
    "ArrowFunctionExpression",
    "CallExpression",
    "ClassExpression",
    "FunctionExpression",
    "NewExpression",
];
const HINT: u32 = hint::NO_NUMBER
    | hint::NO_BOOLEAN
    | hint::NO_NULL
    | hint::NO_STRING
    | hint::NO_UNDEFINED
    | hint::BOTH_LOGICAL_SIDES
    | hint::BOTH_CONDITIONAL_BRANCHES
    | hint::NO_ARRAY_PATTERN_ELEMENT
    | hint::NO_ARRAY_ELEMENT
    | hint::NO_MAP_CALLBACK;

struct Render<'v> {
    renders: Vec<Node<'v>>,
}

impl<'v> Render<'v> {
    /// `createRenderBoundaryChecker`: inside a function or class component.
    fn inside(&self, node: Node<'v>) -> bool {
        find_parent(node, |ancestor| {
            (is_function(ancestor) || ancestor.is("ClassDeclaration") || ancestor.is("ClassExpression"))
                && self.renders.contains(&ancestor)
        })
        .is_some()
    }

    /// `findDynamicCreationSite`.
    fn creation_site(&self, scopes: &Scopes<'_, 'v>, node: Node<'v>, seen: &mut Vec<SymbolId>) -> Option<Node<'v>> {
        let expression = unwrap(node);
        if DYNAMIC.contains(&expression.kind()) {
            return Some(expression);
        }
        match expression.kind() {
            "ConditionalExpression" => {
                let branch = |key: &str, seen: &mut Vec<SymbolId>| {
                    expression
                        .node(key)
                        .and_then(|branch| self.creation_site(scopes, branch, seen))
                };
                branch("consequent", seen).or_else(|| branch("alternate", seen))
            }
            "Identifier" | "JSXIdentifier" => self.source(scopes, variable(scopes, expression)?, seen),
            _ => None,
        }
    }

    /// `findReassignmentCreationSite`.
    fn reassigned(&self, scopes: &Scopes<'_, 'v>, symbol: SymbolId, seen: &mut Vec<SymbolId>) -> Option<Node<'v>> {
        for reference in scopes
            .references(symbol)
            .into_iter()
            .filter(|reference| reference.write)
        {
            let identifier = reference.identifier;
            let Some(assignment) = identifier
                .parent()
                .filter(|parent| parent.is("AssignmentExpression") && parent.node("left") == Some(identifier))
            else {
                continue;
            };
            if let Some(source) = assignment
                .node("right")
                .and_then(|right| self.creation_site(scopes, right, seen))
            {
                return Some(source);
            }
        }
        None
    }

    /// `getDynamicComponentSource(...).creationNode`.
    fn source(&self, scopes: &Scopes<'_, 'v>, symbol: SymbolId, seen: &mut Vec<SymbolId>) -> Option<Node<'v>> {
        if seen.contains(&symbol) {
            return None;
        }
        seen.push(symbol);
        for definition in defs_of(scopes, symbol) {
            let node = definition.node;
            if !self.inside(node) {
                continue;
            }
            if node.is("FunctionDeclaration") || node.is("ClassDeclaration") {
                return Some(node);
            }
            if !node.is("VariableDeclarator") {
                continue;
            }
            if let Some(source) = node
                .node("init")
                .and_then(|init| self.creation_site(scopes, init, seen))
            {
                return Some(source);
            }
            if let Some(source) = self.reassigned(scopes, symbol, seen) {
                return Some(source);
            }
        }
        None
    }
}

/// A value that only picks between existing components: an identifier, a member lookup, or a choice of them.
fn is_pick(node: Node) -> bool {
    let node = unwrap(node);
    match node.kind() {
        "Identifier" | "MemberExpression" => true,
        "ConditionalExpression" => ["consequent", "alternate"]
            .iter()
            .all(|key| node.node(key).is_some_and(is_pick)),
        "LogicalExpression" => ["left", "right"].iter().all(|key| node.node(key).is_some_and(is_pick)),
        _ => false,
    }
}

fn returns_picks(function: Node) -> bool {
    let Some(body) = function.node("body") else {
        return false;
    };
    if !body.is("BlockStatement") {
        return is_pick(body);
    }
    let returns: Vec<Node> = body.subtree().filter(|node| node.is("ReturnStatement")).collect();
    !returns.is_empty()
        && returns.iter().all(|statement| {
            find_parent(*statement, is_function) == Some(function) && statement.node("argument").is_some_and(is_pick)
        })
}

/// Not in eslint-react: a hook call keeps its result across renders, so a component it returns is not a new type
/// each render. `useMemo` counts only when its callback picks an existing component, and `useCallback` never does,
/// since its callback is the component.
fn is_stable_hook_call(call: Node) -> bool {
    let Some(callee) = call.node("callee").map(unwrap) else {
        return false;
    };
    let name = match callee.kind() {
        "Identifier" => callee.name(),
        "MemberExpression" => callee.node("property").and_then(|property| property.name()),
        _ => None,
    };
    let Some(name) = name else { return false };
    let hook = name
        .strip_prefix("use")
        .is_some_and(|rest| rest.starts_with(|first: char| first.is_ascii_uppercase()));
    match name.as_ref() {
        "useCallback" => false,
        "useMemo" => call
            .list("arguments")
            .first()
            .copied()
            .flatten()
            .is_some_and(|callback| is_function(callback) && returns_picks(callback)),
        _ => hook,
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut renders = components(context, HINT);
    renders.extend(
        view.nodes()
            .filter(|node| (node.is("ClassDeclaration") || node.is("ClassExpression")) && is_class_component(*node)),
    );
    let render = Render { renders };
    let mut found = Vec::new();
    for opening in view.nodes().filter(|node| node.is("JSXOpeningElement")) {
        let Some(name) = opening.node("name").filter(|name| name.is("JSXIdentifier")) else {
            continue;
        };
        if !name.name().is_some_and(|text| is_component_name(&text)) {
            continue;
        }
        let Some(symbol) = variable(scopes, name) else { continue };
        let Some(first) = defs_of(scopes, symbol).into_iter().next() else {
            continue;
        };
        if !render.inside(first.node) {
            continue;
        }
        let created = render.source(scopes, symbol, &mut Vec::new());
        if created
            .is_some_and(|node| (node.is("CallExpression") && !is_stable_hook_call(node)) || node.is("NewExpression"))
        {
            found.push(name);
        }
    }
    for name in found {
        context.report_range(RULE, name.start(), Some(name.end()), MESSAGE.to_string());
    }
}
