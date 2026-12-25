//! `loopCall`: the plain `for...of` loop or `map`/`forEach` callback a query runs in, with the place a batched
//! form can go before it, when the loop's item and list stay as they are through every pass.
pub mod effects;
pub mod invariants;
pub mod item_uses;
pub mod result_uses;
pub mod unique_keys;

use super::Ask;
use crate::typescript::rules::collections::loops::{Site, enclosing_loop};
use crate::typescript::rules::signatures::is_function;
use crate::typescript::rules::support::view::Node;
use invariants::{is_reference, plain_chain_root};
use item_uses::{LoopScope, Uses};

const CALLBACK_METHODS: [&str; 2] = ["map", "forEach"];
const BREAK_TARGETS: [&str; 6] = [
    "ForStatement",
    "ForInStatement",
    "ForOfStatement",
    "WhileStatement",
    "DoWhileStatement",
    "SwitchStatement",
];

pub struct LoopCall<'v> {
    pub hoist_before: Node<'v>,
    pub iterable: Node<'v>,
    pub item: String,
    pub body: Node<'v>,
    pub range: (u32, u32),
    pub statement: Node<'v>,
    pub sequential: bool,
    pub looped: Option<Node<'v>>,
}

/// `descendants` with a boundary: the boundary nodes are listed but not walked into.
pub fn descendants_within<'v>(root: Node<'v>, boundary: impl Fn(Node) -> bool) -> Vec<Node<'v>> {
    let mut found = Vec::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        found.push(node);
        if node == root || !boundary(node) {
            pending.extend(node.children().into_iter().rev());
        }
    }
    found
}

fn is_plain_chain(node: Node) -> bool {
    plain_chain_root(node).is_some_and(|root| root.is("Identifier") || root.is("ThisExpression"))
}

fn is_statement_in(node: Node) -> bool {
    node.parent().is_some_and(|parent| {
        (parent.is("BlockStatement") || parent.is("Program")) && parent.nodes("body").contains(&node)
    })
}

fn statement_holding<'v>(body: Node<'v>, call: Node) -> Option<Node<'v>> {
    let statements = if body.is("BlockStatement") {
        body.nodes("body")
    } else {
        vec![body]
    };
    statements
        .into_iter()
        .find(|statement| statement.contains(call) && !statement.is("EmptyStatement"))
}

fn leaves(node: Node, body: Node) -> bool {
    if matches!(node.kind(), "ReturnStatement" | "ThrowStatement" | "YieldExpression") {
        return true;
    }
    if !node.is("BreakStatement") {
        return false;
    }
    let nested = node
        .ancestors()
        .any(|each| body.contains(each) && BREAK_TARGETS.contains(&each.kind()));
    node.node("label").is_some() || !nested
}

fn exits_early(body: Node) -> bool {
    descendants_within(body, is_function)
        .into_iter()
        .any(|node| leaves(node, body))
}

fn is_named_member(callee: Node, owner: &str, name: &str) -> bool {
    callee.is("MemberExpression")
        && !callee.flag("computed")
        && callee
            .node("object")
            .is_some_and(|object| object.is("Identifier") && object.name().as_deref() == Some(owner))
        && callee
            .node("property")
            .is_some_and(|property| property.is("Identifier") && property.name().as_deref() == Some(name))
}

fn holder_of(map_call: Node) -> Option<Node> {
    let mut node = map_call;
    let wrapper = node.parent()?;
    if wrapper.is("CallExpression")
        && wrapper
            .node("callee")
            .is_some_and(|callee| is_named_member(callee, "Promise", "all"))
        && wrapper.list("arguments").len() == 1
    {
        node = wrapper;
    }
    if let Some(awaited) = node.parent().filter(|parent| parent.is("AwaitExpression")) {
        node = awaited;
    }
    let parent = node.parent()?;
    if parent.is("VariableDeclarator") {
        let declaration = parent.parent()?;
        return (parent.node("init") == Some(node) && declaration.list("declarations").len() == 1)
            .then_some(declaration);
    }
    let statement = (parent.is("ExpressionStatement") && parent.node("expression") == Some(node))
        || (parent.is("ReturnStatement") && parent.node("argument") == Some(node));
    statement.then_some(parent)
}

fn awaits_before(body: Node, statement: Node) -> bool {
    body.nodes("body")
        .into_iter()
        .take_while(|before| *before != statement)
        .any(|before| {
            descendants_within(before, is_function)
                .into_iter()
                .any(|node| node.is("AwaitExpression"))
        })
}

fn callback_shape(function: Node) -> Option<Node> {
    let map_call = function.parent().filter(|call| call.is("CallExpression"))?;
    let callee = map_call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
    let method = callee
        .node("property")
        .filter(|property| property.is("Identifier"))
        .and_then(|property| property.name())?;
    let fits = CALLBACK_METHODS.contains(&method.as_ref())
        && map_call.list("arguments").len() == 1
        && function.is("ArrowFunctionExpression")
        && function.flag("async")
        && function.list("params").len() == 1
        && function.node("body").is_some_and(|body| body.is("BlockStatement"));
    fits.then_some(map_call)
}

impl<'v> Ask<'_, '_, 'v> {
    fn uses(&self) -> Uses<'_, '_, 'v> {
        Uses {
            text: self.text,
            scopes: self.scopes,
            types: self.types,
        }
    }

    fn touches_iterable(&self, iterable: Node, body: Node) -> bool {
        let text = self.source(iterable);
        body.descendants().into_iter().any(|node| {
            let candidate = (node.is("Identifier") && is_reference(node)) || node.is("MemberExpression");
            candidate && self.source(node) == text
        })
    }

    fn is_array_of(&self, iterable: Node) -> bool {
        is_plain_chain(iterable) && self.types.borrow_mut().has_array_type(iterable)
    }

    fn stays(&self, item: Node, iterable: Node, scope: LoopScope) -> bool {
        let uses = self.uses();
        uses.is_item_stable(item, scope) && uses.is_iterable_stable(iterable, scope)
    }

    fn for_of_call(&self, call: Node<'v>, looped: Node<'v>) -> Option<LoopCall<'v>> {
        let left = looped.node("left").filter(|left| left.is("VariableDeclaration"))?;
        let declarations = left.nodes("declarations");
        let item = declarations
            .first()
            .and_then(|declarator| declarator.node("id"))
            .filter(|id| id.is("Identifier"))?;
        let (iterable, body) = (looped.node("right")?, looped.node("body")?);
        let statement = statement_holding(body, call)?;
        let scope = LoopScope { body, target: call };
        let fits = !looped.flag("await")
            && declarations.len() == 1
            && is_statement_in(looped)
            && self.is_array_of(iterable)
            && !self.touches_iterable(iterable, body)
            && self.stays(item, iterable, scope)
            && !exits_early(body);
        let item = item.name()?.into_owned();
        fits.then_some(LoopCall {
            hoist_before: looped,
            iterable,
            item,
            body,
            range: (looped.start(), looped.end()),
            statement,
            sequential: true,
            looped: Some(looped),
        })
    }

    fn is_async_context(&self, statement: Node) -> bool {
        match statement.ancestors().find(|ancestor| is_function(*ancestor)) {
            Some(owner) => owner.flag("async"),
            None => self.module,
        }
    }

    fn callback_call(&self, call: Node<'v>, function: Node<'v>) -> Option<LoopCall<'v>> {
        let map_call = callback_shape(function)?;
        let item = function
            .list("params")
            .into_iter()
            .next()
            .flatten()
            .filter(|item| item.is("Identifier"))?;
        let body = function.node("body").filter(|body| body.is("BlockStatement"))?;
        let iterable = map_call.node("callee")?.node("object")?;
        let hoist_before = holder_of(map_call)?;
        let statement = statement_holding(body, call)?;
        let scope = LoopScope { body, target: call };
        let fits = is_statement_in(hoist_before)
            && self.is_async_context(hoist_before)
            && !self.touches_iterable(iterable, body)
            && self.is_array_of(iterable)
            && self.stays(item, iterable, scope)
            && !awaits_before(body, statement);
        let item = item.name()?.into_owned();
        fits.then_some(LoopCall {
            hoist_before,
            iterable,
            item,
            body,
            range: (function.start(), function.end()),
            statement,
            sequential: false,
            looped: None,
        })
    }

    /// `loopCall`.
    pub fn loop_call(&self, call: Node<'v>) -> Option<LoopCall<'v>> {
        match enclosing_loop(call, self.types)?? {
            Site::Loop(looped) if looped.is("ForOfStatement") => self.for_of_call(call, looped),
            Site::Loop(_) => None,
            Site::Callback(function) => self.callback_call(call, function),
        }
    }
}

/// `resultDeclarator`: the declarator of `const name = await call;` when that is the loop's statement.
pub fn result_declarator<'v>(found: &LoopCall<'v>, call: Node) -> Option<Node<'v>> {
    let statement = found.statement;
    let declarations = statement.nodes("declarations");
    let declarator = declarations
        .first()
        .copied()
        .filter(|_| statement.is("VariableDeclaration") && declarations.len() == 1)?;
    let init = declarator.node("init")?;
    let awaited = init.is("AwaitExpression") && init.node("argument") == Some(call);
    (awaited && declarator.node("id").is_some_and(|id| id.is("Identifier"))).then_some(declarator)
}
