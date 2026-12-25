//! `no-managed-resource-construction-outside-composition-roots`: long-lived resources (services, clients, pools,
//! servers and the like) are built only in the composition root and passed in as parameters. A construction that is
//! only the default of a parameter is allowed (#5064): a caller can already pass another one.
use crate::typescript::rules::Context;
use crate::typescript::rules::support::composition_root::is_composition_root;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::borrow::Cow;
use std::sync::LazyLock;

const RULE: &str = "no-managed-resource-construction-outside-composition-roots";
const MANAGED_SUFFIXES: &str = "Service|Client|Pool|Cache|Store|Scheduler|Transport|Adapter|Server|Worker|Connection|Queue|Producer|Consumer|Broker|Gateway|Database|DatabaseSync|Emitter";
const MANAGED_NAMES: &str = "Redis|Stripe|Octokit|OpenAI|Socket|WebSocket";
static MANAGED_RESOURCE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!("(?:{MANAGED_SUFFIXES})$|^(?:{MANAGED_NAMES})$")).expect("pattern"));
static VALUE_OBJECT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:Error|URL|Map|Set|WeakMap|WeakSet|Date|RegExp|Request|Response)$|(?:Request|Response|Command)$")
        .expect("pattern")
});
static RESOURCE_FACTORY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^create(?:Server|SecureServer|Client|Pool|Connection|Worker|Transport|Queue|Cache|Store|Scheduler)$")
        .expect("pattern")
});
const RESOURCE_FACTORY_MEMBERS: [&str; 1] = ["axios.create"];

fn message(name: &str) -> String {
    format!(
        "Construct {name} only in the composition root (src/main/composition-root.ts, main.ts or server.ts) and pass it in as a parameter. An exception fits only when it is a plain value, not a long-lived resource."
    )
}

/// `calleeName` of `call-text.mts`: an identifier, or the identifier property of a member that is not computed.
fn callee_name(callee: Node) -> Option<String> {
    if callee.is("Identifier") {
        return callee.name().map(Cow::into_owned);
    }
    if callee.is("MemberExpression") && !callee.flag("computed") {
        let property = callee.node("property").filter(|property| property.is("Identifier"))?;
        return property.name().map(Cow::into_owned);
    }
    None
}

fn is_resource_factory_call(callee: Node, name: &str) -> bool {
    if RESOURCE_FACTORY.is_match(name) {
        return true;
    }
    callee.is("MemberExpression")
        && callee.node("object").is_some_and(|object| {
            object.is("Identifier")
                && object
                    .name()
                    .is_some_and(|object| RESOURCE_FACTORY_MEMBERS.contains(&format!("{object}.{name}").as_str()))
        })
}

/// Expressions that hand their one value on unchanged.
const WRAPPERS: [&str; 5] = [
    "TSAsExpression",
    "TSSatisfiesExpression",
    "TSNonNullExpression",
    "TSTypeAssertion",
    "AwaitExpression",
];
const PATTERNS: [&str; 6] = [
    "AssignmentPattern",
    "ObjectPattern",
    "ArrayPattern",
    "Property",
    "RestElement",
    "TSParameterProperty",
];

/// Whether the node is the default value of a function's parameter, also inside a destructured one.
fn parameter_default(node: Node) -> bool {
    let mut value = node;
    while let Some(wrapper) = value.parent().filter(|parent| WRAPPERS.contains(&parent.kind())) {
        value = wrapper;
    }
    let is_default = value.parent().is_some_and(|parent| {
        parent.is("AssignmentPattern") && parent.node("right").is_some_and(|right| right.start() == value.start())
    });
    is_default
        && value
            .ancestors()
            .find(|at| !PATTERNS.contains(&at.kind()))
            .is_some_and(|at| at.kind().contains("Function"))
}

fn finding(node: Node) -> Option<String> {
    let callee = node.node("callee")?;
    let name = callee_name(callee)?;
    let found = match node.kind() {
        "NewExpression" => MANAGED_RESOURCE.is_match(&name) && !VALUE_OBJECT.is_match(&name),
        "CallExpression" => is_resource_factory_call(callee, &name),
        _ => false,
    };
    found.then(|| message(&name))
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    if is_composition_root(context, RULE) {
        return;
    }
    let found: Vec<(u32, u32, String)> = view
        .nodes()
        .filter(|node| !parameter_default(*node))
        .filter_map(|node| finding(node).map(|text| (node.start(), node.end(), text)))
        .collect();
    for (start, end, text) in found {
        context.report_range(RULE, start, Some(end), text);
    }
}
