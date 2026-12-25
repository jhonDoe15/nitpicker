//! Where a timer stands in a test: in code the test runs and waits for, or in a function it hands to the code under
//! test, which plays slow work.
use crate::typescript::rules::security_values::{is_function_node, variable_of};
use crate::typescript::rules::support::nodes::is_identifier_in;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_assertions::unowned_async::nodes::property_name;
use crate::typescript::rules::test_quality::test_calls::{
    chain_has_property, enclosing_function, is_test_function_chain,
};

const HOOKS: [&str; 6] = ["beforeEach", "afterEach", "beforeAll", "afterAll", "before", "after"];
const FLOW_METHODS: [&str; 15] = [
    "act",
    "then",
    "catch",
    "finally",
    "map",
    "flatMap",
    "forEach",
    "filter",
    "reduce",
    "evaluate",
    "evaluateHandle",
    "waitFor",
    "poll",
    "toPass",
    "step",
];
const CHAINED: [&str; 3] = ["then", "catch", "finally"];
const ALL: [&str; 2] = ["all", "allSettled"];
const LOOPS: [&str; 3] = ["WhileStatement", "DoWhileStatement", "ForStatement"];
const MAX_DEPTH: usize = 4;

#[derive(PartialEq)]
enum Given {
    ToRunner,
    ToFlow,
    Away,
}

fn callee_name(call: Node) -> Option<String> {
    let callee = call.node("callee")?;
    if callee.is("Identifier") {
        return callee.name().map(|name| name.into_owned());
    }
    property_name(Some(callee))
}

fn given(owner: Node) -> Given {
    if owner.is("NewExpression") {
        let promise = is_identifier_in(owner.node("callee"), &["Promise"]);
        return if promise { Given::ToFlow } else { Given::Away };
    }
    let Some(callee) = owner.node("callee") else {
        return Given::Away;
    };
    let name = callee_name(owner).unwrap_or_default();
    let hook =
        HOOKS.contains(&name.as_str()) && (callee.is("Identifier") || is_identifier_in(callee.node("object"), &["t"]));
    if is_test_function_chain(callee) && !chain_has_property(callee, "extend") || hook {
        return Given::ToRunner;
    }
    if FLOW_METHODS.contains(&name.as_str()) {
        Given::ToFlow
    } else {
        Given::Away
    }
}

fn argument_owner(node: Node) -> Option<Node> {
    node.parent().filter(|parent| {
        (parent.is("CallExpression") || parent.is("NewExpression")) && parent.nodes("arguments").contains(&node)
    })
}

fn asserts_after(function: Node, sleep: Node) -> bool {
    function
        .descendants()
        .into_iter()
        .filter(|node| node.start() > sleep.start())
        .any(|node| {
            let callee = node.node("callee").filter(|_| node.is("CallExpression"));
            let root = std::iter::successors(callee, |link| link.node("object").or_else(|| link.node("callee"))).last();
            is_identifier_in(root, &["expect", "assert"])
        })
}

pub fn declared_id(function: Node) -> Option<Node> {
    if function.is("FunctionDeclaration") {
        return function.node("id");
    }
    let declarator = function
        .parent()
        .filter(|parent| parent.is("VariableDeclarator") && parent.node("init") == Some(function))?;
    declarator.node("id").filter(|id| id.is("Identifier"))
}

pub fn references_of<'s>(scopes: &Scopes<'_, 's>, id: Node<'s>) -> Vec<Node<'s>> {
    let Some(symbol) = variable_of(scopes, id) else {
        return Vec::new();
    };
    scopes
        .references(symbol)
        .into_iter()
        .filter(|reference| reference.read)
        .map(|reference| reference.identifier)
        .collect()
}

fn is_value_of_property(node: Node) -> bool {
    let Some(property) = node
        .parent()
        .filter(|parent| parent.is("Property") && parent.node("value") == Some(node))
    else {
        return false;
    };
    let owner = property.parent().and_then(argument_owner);
    !owner
        .and_then(|call| call.node("callee"))
        .is_some_and(|callee| chain_has_property(callee, "extend"))
}

fn passed_on(reference: Node) -> bool {
    argument_owner(reference).is_some_and(|owner| given(owner) == Given::Away) || is_value_of_property(reference)
}

fn assigned_to_member(function: Node) -> bool {
    function.parent().is_some_and(|parent| {
        parent.is("AssignmentExpression") && parent.node("left").is_some_and(|left| left.is("MemberExpression"))
    })
}

/// A class member or a generator runs when something else asks for it.
fn run_by_others(function: Node) -> bool {
    let member = function
        .parent()
        .is_some_and(|parent| matches!(parent.kind(), "MethodDefinition" | "PropertyDefinition"));
    member || function.flag("generator")
}

fn is_mocked(owner: Node) -> bool {
    let name = callee_name(owner).unwrap_or_default();
    let object = owner.node("callee").and_then(|callee| callee.node("object"));
    is_identifier_in(object, &["vi", "jest"]) && name == "fn" || name.starts_with("mock")
}

/// Kept in an object or an array, returned by another function, or passed on by name.
fn given_away<'s>(scopes: &Scopes<'_, 's>, function: Node<'s>) -> bool {
    let kept = function.parent().is_some_and(|parent| {
        let returned = parent.is("ArrowFunctionExpression") && parent.node("body") == Some(function);
        returned || matches!(parent.kind(), "ArrayExpression" | "ReturnStatement")
    });
    kept || is_value_of_property(function)
        || assigned_to_member(function)
        || declared_id(function).is_some_and(|id| references_of(scopes, id).into_iter().any(passed_on))
}

pub fn handed_over<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> bool {
    for function in node.ancestors().filter(|ancestor| is_function_node(*ancestor)) {
        if run_by_others(function) {
            return true;
        }
        let owner = argument_owner(function);
        match owner.map(given) {
            Some(Given::ToRunner) => return false,
            Some(Given::ToFlow) => continue,
            Some(Given::Away) => {}
            None if given_away(scopes, function) => {}
            None => continue,
        }
        return owner.is_some_and(is_mocked) || !asserts_after(function, node);
    }
    false
}

/// The value of `node` with the `.then`, `.catch` and `.finally` calls on it.
pub fn chained(node: Node) -> Node {
    let mut current = node;
    while let Some(member) = current.parent().filter(|parent| {
        parent.is("MemberExpression")
            && parent.node("object") == Some(current)
            && CHAINED.contains(&property_name(Some(*parent)).unwrap_or_default().as_str())
    }) {
        let Some(call) = member.parent().filter(|parent| parent.is("CallExpression")) else {
            break;
        };
        current = call;
    }
    current
}

fn joined_in_all(node: Node) -> bool {
    let Some(array) = node.parent().filter(|parent| parent.is("ArrayExpression")) else {
        return false;
    };
    let Some(call) = argument_owner(array) else {
        return false;
    };
    let promise = call.node("callee").and_then(|callee| callee.node("object"));
    is_identifier_in(promise, &["Promise"]) && ALL.contains(&callee_name(call).unwrap_or_default().as_str())
}

/// Whether the test waits for this value: awaited, joined, returned, or kept and awaited later.
pub fn waited<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> bool {
    waited_within(scopes, node, 0)
}

fn waited_within<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>, depth: usize) -> bool {
    let value = chained(node);
    let Some(parent) = value.parent() else { return false };
    if parent.is("AwaitExpression") || parent.is("ReturnStatement") || joined_in_all(value) {
        return true;
    }
    if parent.is("ArrowFunctionExpression") && parent.node("body") == Some(value) {
        return argument_owner(parent).is_some_and(|owner| given(owner) != Given::Away);
    }
    let kept = parent.is("VariableDeclarator") && parent.node("init") == Some(value);
    let id = parent.node("id").filter(|id| kept && id.is("Identifier"));
    depth < MAX_DEPTH
        && id.is_some_and(|id| {
            references_of(scopes, id)
                .into_iter()
                .any(|reference| waited_within(scopes, reference, depth + 1))
        })
}

fn waits_for_a_condition(looped: Node) -> bool {
    match looped.kind() {
        "WhileStatement" | "DoWhileStatement" => true,
        "ForStatement" => {
            let both = looped.node("test").is_some_and(|test| test.is("LogicalExpression"));
            both || looped
                .descendants()
                .into_iter()
                .any(|node| matches!(node.kind(), "BreakStatement" | "ReturnStatement"))
        }
        _ => false,
    }
}

/// A sleep between two looks at a condition, which `no-interval-polling-in-tests` reads.
pub fn polls(node: Node) -> bool {
    let boundary = enclosing_function(node);
    node.ancestors()
        .take_while(|ancestor| Some(*ancestor) != boundary)
        .any(waits_for_a_condition)
}

pub fn polled(node: Node) -> bool {
    let boundary = enclosing_function(node);
    node.ancestors()
        .take_while(|ancestor| Some(*ancestor) != boundary)
        .any(|ancestor| LOOPS.contains(&ancestor.kind()))
}
