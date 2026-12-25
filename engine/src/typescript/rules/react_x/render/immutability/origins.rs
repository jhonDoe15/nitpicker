//! Where the values the immutability rule follows come from: `resolveVariableOrigin`, `isInitializedFromCall` and
//! `classifyFrozenOrigin`.
use super::super::{defs_of, is_function, is_identifier, is_ref_name, member_chain, variable};
use crate::typescript::rules::Context;
use crate::typescript::rules::react_x::{callee_name, is_api, unwrap};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

const MUTATING_HOOKS: [&str; 4] = ["useHistory", "useNavigate", "useNavigation", "useRouter"];
const EXPRESSIONS: [&str; 35] = [
    "ArrayExpression",
    "ArrayPattern",
    "ArrowFunctionExpression",
    "AssignmentExpression",
    "AwaitExpression",
    "BinaryExpression",
    "CallExpression",
    "ChainExpression",
    "ClassExpression",
    "ConditionalExpression",
    "FunctionExpression",
    "Identifier",
    "ImportExpression",
    "JSXElement",
    "JSXFragment",
    "Literal",
    "LogicalExpression",
    "MemberExpression",
    "MetaProperty",
    "NewExpression",
    "ObjectExpression",
    "ObjectPattern",
    "SequenceExpression",
    "Super",
    "TSAsExpression",
    "TSInstantiationExpression",
    "TSNonNullExpression",
    "TSSatisfiesExpression",
    "TSTypeAssertion",
    "TaggedTemplateExpression",
    "TemplateLiteral",
    "ThisExpression",
    "UnaryExpression",
    "UpdateExpression",
    "YieldExpression",
];

/// What a frozen value is: a component's props, a state value, a shallow copy of one, or an element of one.
pub enum Frozen {
    Props(String),
    State(String, String),
    ShallowCopy(String, String),
    Iterator(String, String),
}

impl Frozen {
    pub fn name(&self) -> &str {
        match self {
            Frozen::Props(name) | Frozen::State(name, _) | Frozen::ShallowCopy(name, _) | Frozen::Iterator(name, _) => {
                name
            }
        }
    }
}

/// `Check.isExpression`.
pub fn is_expression(node: Node) -> bool {
    EXPRESSIONS.contains(&node.kind())
}

fn single_def<'s>(
    scopes: &Scopes<'_, 's>,
    symbol: SymbolId,
) -> Option<crate::typescript::rules::support::scope::Def<'s>> {
    let mut found = defs_of(scopes, symbol);
    (found.len() == 1).then(|| found.remove(0))
}

/// `resolveVariableOrigin`: through `const a = b` to the variable `b` names.
pub fn variable_origin(scopes: &Scopes, symbol: SymbolId, seen: &mut Vec<SymbolId>) -> SymbolId {
    if seen.contains(&symbol) {
        return symbol;
    }
    seen.push(symbol);
    let Some(init) = single_def(scopes, symbol)
        .filter(|definition| definition.kind == DefKind::Variable)
        .and_then(|definition| definition.node.node("init"))
    else {
        return symbol;
    };
    let init = unwrap(init);
    if !init.is("Identifier") {
        return symbol;
    }
    match variable(scopes, init) {
        Some(source) => variable_origin(scopes, source, seen),
        None => symbol,
    }
}

/// `isInitializedFromCall`: the base of the chain is a variable a call that passes `test` initializes.
fn initialized_from_call(scopes: &Scopes, node: Node, test: impl Fn(Node) -> bool) -> bool {
    let Some(root) = member_chain(node)
        .first()
        .copied()
        .filter(|root| is_identifier(*root, None))
    else {
        return false;
    };
    let Some(symbol) = variable(scopes, root) else {
        return false;
    };
    let origin = variable_origin(scopes, symbol, &mut Vec::new());
    let Some(definition) = single_def(scopes, origin).filter(|definition| definition.kind == DefKind::Variable) else {
        return false;
    };
    definition
        .node
        .node("init")
        .map(unwrap)
        .is_some_and(|init| init.is("CallExpression") && test(init))
}

/// `isKnownNonMutatingMethodCall`: a method of what a router hook returns.
pub fn is_router_call(context: &Context, scopes: &Scopes, call: Node) -> bool {
    let Some(callee) = call.node("callee").map(unwrap).filter(|callee| is_expression(*callee)) else {
        return false;
    };
    initialized_from_call(scopes, callee, |init| {
        init.node("callee")
            .is_some_and(|hook| MUTATING_HOOKS.iter().any(|name| is_api(context, unwrap(hook), name)))
    })
}

/// The methods of an imperative handle (a timer, a request, a subscription) that act on it, not on a value
/// rendering reads.
const HANDLE_METHODS: [&str; 7] = ["abort", "cancel", "clear", "dispose", "reset", "start", "stop"];
/// React's own hooks, whose results are values that rendering reads, not handles.
const REACT_HOOKS: [&str; 13] = [
    "useActionState",
    "useCallback",
    "useContext",
    "useDeferredValue",
    "useId",
    "useMemo",
    "useOptimistic",
    "useReducer",
    "useRef",
    "useState",
    "useSyncExternalStore",
    "useTransition",
    "use",
];

fn is_custom_hook_call(init: Node) -> bool {
    callee_name(init).is_some_and(|name| {
        let hook = name
            .strip_prefix("use")
            .is_some_and(|rest| rest.starts_with(|first: char| first.is_ascii_uppercase()));
        hook && !REACT_HOOKS.contains(&name.as_str())
    })
}

/// Not in eslint-react: `timer.clear()` or `api.abort()` on what a custom hook returns acts on a handle, not on
/// a value rendering reads.
pub fn is_handle_call(scopes: &Scopes, call: Node) -> bool {
    let Some(callee) = call
        .node("callee")
        .map(unwrap)
        .filter(|callee| callee.is("MemberExpression"))
    else {
        return false;
    };
    let Some(method) = callee_name(call) else { return false };
    let Some(object) = callee.node("object") else {
        return false;
    };
    HANDLE_METHODS.contains(&method.as_str()) && initialized_from_call(scopes, object, is_custom_hook_call)
}

/// `isRefLikeChain`: a ref-like name along the chain, or a base `useRef` initializes.
pub fn is_ref_chain(scopes: &Scopes, node: Node) -> bool {
    let unwrapped = unwrap(node);
    let named = is_expression(unwrapped)
        && member_chain(unwrapped)
            .iter()
            .any(|member| is_identifier(*member, None) && member.name().is_some_and(|name| is_ref_name(&name)));
    named || initialized_from_call(scopes, node, |init| callee_name(init).as_deref() == Some("useRef"))
}

fn within(node: Node, ancestor: Node) -> bool {
    node == ancestor || node.ancestors().any(|each| each == ancestor)
}

/// `getStateHookName`.
fn state_hook(context: &Context, init: Node) -> Option<String> {
    let name = callee_name(init);
    if name.as_deref() == Some("useState") {
        return name;
    }
    let reducer = init
        .node("callee")
        .is_some_and(|callee| is_api(context, unwrap(callee), "useReducer"));
    reducer.then(|| "useReducer".to_string())
}

fn from_identifier(
    context: &Context,
    scopes: &Scopes,
    node: Node,
    components: &[Node],
    seen: &mut Vec<SymbolId>,
) -> Option<Frozen> {
    let node = unwrap(node);
    if !is_identifier(node, None) {
        return None;
    }
    frozen(context, scopes, variable(scopes, node)?, components, seen)
}

/// `classifyFrozenOrigin`.
pub fn frozen(
    context: &Context,
    scopes: &Scopes,
    symbol: SymbolId,
    components: &[Node],
    seen: &mut Vec<SymbolId>,
) -> Option<Frozen> {
    if seen.contains(&symbol) {
        return None;
    }
    seen.push(symbol);
    let origin = variable_origin(scopes, symbol, &mut Vec::new());
    let name = scopes.name(origin).to_string();
    let definition = single_def(scopes, origin)?;
    if definition.kind == DefKind::Parameter && is_function(definition.node) && components.contains(&definition.node) {
        let first = definition.node.nodes("params").into_iter().next();
        if first.is_some_and(|first| within(definition.name, first)) {
            return Some(Frozen::Props(name));
        }
    }
    if definition.kind != DefKind::Variable {
        return None;
    }
    let Some(init) = definition.node.node("init") else {
        let declaration = definition.node.parent()?;
        let lookup = declaration
            .parent()
            .filter(|lookup| lookup.is("ForOfStatement") && lookup.node("left") == Some(declaration))?;
        let root = member_chain(lookup.node("right")?).first().copied()?;
        let inner = from_identifier(context, scopes, root, components, seen)?;
        return Some(Frozen::Iterator(name, inner.name().to_string()));
    };
    let init = unwrap(init);
    match init.kind() {
        "CallExpression" => {
            let hook = state_hook(context, init)?;
            let first = definition
                .node
                .node("id")
                .filter(|id| id.is("ArrayPattern"))?
                .list("elements")
                .into_iter()
                .next()
                .flatten()?;
            within(definition.name, first).then_some(Frozen::State(name, hook))
        }
        "ArrayExpression" | "ObjectExpression" => {
            let key = if init.is("ObjectExpression") {
                "properties"
            } else {
                "elements"
            };
            init.list(key)
                .into_iter()
                .flatten()
                .filter(|element| element.is("SpreadElement"))
                .find_map(|element| {
                    let inner = from_identifier(context, scopes, element.node("argument")?, components, seen)?;
                    Some(Frozen::ShallowCopy(name.clone(), inner.name().to_string()))
                })
        }
        _ => None,
    }
}
