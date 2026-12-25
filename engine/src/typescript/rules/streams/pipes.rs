//! `no-pipe-dropping-errors`: a `.pipe()` chain whose earlier streams have no error listener, so a failure of the
//! source or of a middle stream is never reported. Ported from `no-pipe-dropping-errors.mts` and `pipe-origins.mts`.
use crate::typescript::rules::Context;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_assertions::unowned_async::nodes::{
    ModuleBindings, imported_callee_name, module_bindings,
};
use crate::typescript::rules::writes::syntax::constant_initializer;
use std::collections::HashSet;

const RULE: &str = "no-pipe-dropping-errors";
const MESSAGE: &str = "`.pipe()` does not forward errors or destroy the other streams, so a failure of the source or of a middle stream is never reported, the awaiting code never settles and descriptors stay open. Use `pipeline(a, b, c)` from 'node:stream/promises' (or 'node:stream' with a callback), or listen for 'error' on every stream before the last. An exception fits only a CLI entry point where the default crash is intended.";

const STREAM_MODULES: &[&str] = &[
    "fs",
    "node:fs",
    "graceful-fs",
    "stream",
    "node:stream",
    "zlib",
    "node:zlib",
    "crypto",
    "node:crypto",
];
const CREATORS: &[&str] = &[
    "createReadStream",
    "createWriteStream",
    "createGzip",
    "createGunzip",
    "createDeflate",
    "createInflate",
    "createUnzip",
    "createBrotliCompress",
    "createBrotliDecompress",
    "createHash",
    "createHmac",
    "createCipheriv",
    "createDecipheriv",
];
const CLASSES: &[&str] = &["Readable", "Writable", "Transform", "PassThrough", "Duplex"];
const MEMBER_CREATORS: &[&str] = &["createReadStream", "createWriteStream", "stream"];
const READABLE_FACTORIES: &[&str] = &["from", "fromWeb"];
const LISTENERS: &[&str] = &["on", "once", "addListener", "prependListener"];
const MAX_DEPTH: usize = 3;
const COMPLETION_EVENTS: &[&str] = &["finish", "end", "close", "error"];
const PIPELINES: &[&str] = &["pipeline", "finished"];
const FINISH_EVENTS: &[&str] = &["finish", "end", "close"];
const WRAPPERS: &[&str] = &[
    "ChainExpression",
    "TSAsExpression",
    "TSSatisfiesExpression",
    "TSNonNullExpression",
    "TSTypeAssertion",
];

struct Env<'e, 'a, 's> {
    text: &'a str,
    scopes: &'e Scopes<'a, 's>,
    bindings: ModuleBindings,
}

#[derive(Default)]
struct Facts {
    handled: HashSet<String>,
    completed: HashSet<String>,
}

/// `unwrapped` of `stream-sources.mts`: under awaits, optional chains and type assertions, repeatedly.
fn unwrapped(mut node: Node) -> Node {
    loop {
        let inner = if node.is("AwaitExpression") {
            node.node("argument")
        } else if WRAPPERS.contains(&node.kind()) {
            node.node("expression")
        } else {
            None
        };
        match inner {
            Some(inner) => node = inner,
            None => return node,
        }
    }
}

fn name_of(node: Node) -> String {
    node.name().map(|name| name.into_owned()).unwrap_or_default()
}

fn args(call: Node) -> Vec<Option<Node>> {
    call.list("arguments")
}

fn first_arg(call: Node) -> Option<Node> {
    args(call).first().copied().flatten()
}

fn string_literal(node: Option<Node>) -> Option<String> {
    node.filter(|node| node.is("Literal"))
        .and_then(|node| node.text("value"))
        .map(|text| text.into_owned())
}

/// `memberCall`: the object and name of a call through a plain (not computed) member.
fn member_call(call: Node) -> Option<(Node, String)> {
    let callee = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
    Some((
        callee.node("object")?,
        callee.node("property").map(name_of).unwrap_or_default(),
    ))
}

fn listens_for_error(call: Node) -> bool {
    member_call(call).is_some_and(|(_, name)| LISTENERS.contains(&name.as_str()))
        && string_literal(first_arg(call)).as_deref() == Some("error")
}

/// `listenedEvent`: the event of an `on` or `once` call, also through a computed member.
fn listened_event(call: Node) -> Option<String> {
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    let property = callee.node("property").map(name_of).unwrap_or_default();
    let event = first_arg(call).filter(|event| event.is("Literal"))?;
    ["on", "once"]
        .contains(&property.as_str())
        .then(|| event.text("value").map(|text| text.into_owned()).unwrap_or_default())
}

fn is_pipe(node: Node) -> bool {
    let Some(callee) = node.node("callee").filter(|_| node.is("CallExpression")) else {
        return false;
    };
    callee.is("MemberExpression")
        && !callee.flag("computed")
        && callee.node("property").map(name_of).as_deref() == Some("pipe")
        && !args(node).is_empty()
}

fn pipe_receiver(call: Node) -> Option<Node> {
    let callee = call.node("callee")?;
    if callee.is("MemberExpression") {
        callee.node("object")
    } else {
        Some(callee)
    }
}

fn chain_of_pipes(outer: Node) -> Vec<Node> {
    let mut pipes = vec![outer];
    let mut receivers: Vec<Node> = pipe_receiver(outer).map(unwrapped).into_iter().collect();
    let mut index = 0;
    while index < receivers.len() {
        let receiver = receivers[index];
        if is_pipe(receiver) {
            pipes.push(receiver);
            receivers.extend(pipe_receiver(receiver).map(unwrapped));
        }
        index += 1;
    }
    pipes.reverse();
    pipes
}

fn feeds_pipe(call: Node) -> bool {
    let Some(member) = call.parent().filter(|member| member.is("MemberExpression")) else {
        return false;
    };
    member.node("object") == Some(call) && member.parent().is_some_and(is_pipe)
}

fn result_used(call: Node) -> bool {
    let Some(parent) = call.parent() else { return false };
    if parent.is("MemberExpression") && parent.node("object") == Some(call) {
        let listener = parent.parent().filter(|listener| listener.is("CallExpression"));
        let event = listener.and_then(first_arg);
        let property = parent.node("property").map(name_of).unwrap_or_default();
        return LISTENERS.contains(&property.as_str())
            && event.is_some_and(|event| event.is("Literal"))
            && event
                .and_then(|event| event.text("value"))
                .is_some_and(|value| COMPLETION_EVENTS.contains(&value.as_ref()));
    }
    !parent.is("ExpressionStatement") && !is_pipe(parent) && !parent.is("ChainExpression")
}

fn receiver_listens(node: Node) -> bool {
    let mut current = unwrapped(node);
    loop {
        if !current.is("CallExpression") {
            return false;
        }
        if listens_for_error(current) {
            return true;
        }
        match current
            .node("callee")
            .filter(|callee| callee.is("MemberExpression"))
            .and_then(|callee| callee.node("object"))
        {
            Some(object) => current = unwrapped(object),
            None => return false,
        }
    }
}

impl<'s> Env<'_, '_, 's> {
    fn named_streams(&self, node: Node) -> Option<String> {
        let current = unwrapped(node);
        (current.is("Identifier") || current.is("MemberExpression")).then(|| {
            self.text
                .get(current.start() as usize..current.end() as usize)
                .unwrap_or_default()
                .to_string()
        })
    }

    fn creates_stream(&self, call: Node) -> bool {
        let bindings = &self.bindings;
        if call
            .node("callee")
            .and_then(|callee| imported_callee_name(callee, bindings))
            .is_some_and(|name| CREATORS.contains(&name.as_str()))
        {
            return true;
        }
        let Some((object, name)) = member_call(call) else {
            return false;
        };
        let owner = name_of(object);
        MEMBER_CREATORS.contains(&name.as_str())
            || (READABLE_FACTORIES.contains(&name.as_str())
                && bindings.named.get(&owner).unwrap_or(&owner) == "Readable")
    }

    /// `originStep` of one node: `Ok` is the answer, `Err` the node to look at next and its depth.
    fn origin_step(&self, node: Node<'s>, depth: usize) -> Result<bool, (Node<'s>, usize)> {
        let current = unwrapped(node);
        if current.is("NewExpression") {
            let callee = current.node("callee").map(name_of).unwrap_or_default();
            return Ok(self
                .bindings
                .named
                .get(&callee)
                .is_some_and(|class| CLASSES.contains(&class.as_str())));
        }
        if current.is("Identifier") && depth < MAX_DEPTH {
            return match constant_initializer(self.scopes, current) {
                Some(init) => Err((init, depth + 1)),
                None => Ok(false),
            };
        }
        if !current.is("CallExpression") {
            return Ok(false);
        }
        match member_call(current) {
            Some((_, name)) if name == "pipe" => first_arg(current).map_or(Ok(false), |target| Err((target, depth))),
            Some((object, name)) if LISTENERS.contains(&name.as_str()) => Err((object, depth)),
            _ => Ok(self.creates_stream(current)),
        }
    }

    fn is_stream_origin(&self, start: Node<'s>) -> bool {
        let mut next = (start, 0);
        loop {
            match self.origin_step(next.0, next.1) {
                Ok(answer) => return answer,
                Err(step) => next = step,
            }
        }
    }

    fn record_call(&self, call: Node, facts: &mut Facts) {
        let Some(callee) = call.node("callee").map(unwrapped) else {
            return;
        };
        let owner = if callee.is("MemberExpression") {
            callee.node("object")
        } else {
            None
        };
        let owner_name = owner.and_then(|owner| self.named_streams(owner));
        if let Some(name) = &owner_name {
            if listens_for_error(call) {
                facts.handled.insert(name.clone());
            }
            if listened_event(call).is_some_and(|event| FINISH_EVENTS.contains(&event.as_str())) {
                facts.completed.insert(name.clone());
            }
        }
        let name = if callee.is("MemberExpression") {
            callee.node("property").map(name_of)
        } else {
            Some(name_of(callee))
        }
        .unwrap_or_default();
        if PIPELINES.contains(&name.as_str()) {
            for argument in args(call).into_iter().flatten() {
                facts.handled.extend(self.named_streams(argument));
            }
        }
    }

    fn drops_errors(&self, facts: &Facts, outer: Node) -> bool {
        let pipes = chain_of_pipes(outer);
        let root = pipes.first().and_then(|first| pipe_receiver(*first));
        let middles: Vec<Node> = pipes[..pipes.len() - 1]
            .iter()
            .filter_map(|each| first_arg(*each))
            .collect();
        let unhandled = |stream: Node| {
            let name = self.named_streams(stream);
            !receiver_listens(stream) && name.is_none_or(|name| !facts.handled.contains(&name))
        };
        let target = if pipes.len() == 1 { first_arg(outer) } else { None };
        let awaited = target.is_some_and(|target| {
            facts
                .completed
                .contains(&self.named_streams(target).unwrap_or_default())
        });
        let from_root = root.is_some_and(|root| {
            self.is_stream_origin(root) && std::iter::once(root).chain(middles.iter().copied()).any(unhandled)
        });
        let lost = from_root
            || middles
                .iter()
                .any(|stream| self.is_stream_origin(*stream) && unhandled(*stream));
        lost && (pipes.len() > 1 || result_used(outer) || awaited)
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        text: context.file.text,
        scopes,
        bindings: module_bindings(view.program(), STREAM_MODULES),
    };
    let mut facts = Facts::default();
    let mut chains = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        env.record_call(call, &mut facts);
        if is_pipe(call) && !feeds_pipe(call) {
            chains.push(call);
        }
    }
    let found: Vec<(u32, u32)> = chains
        .into_iter()
        .filter(|chain| env.drops_errors(&facts, *chain))
        .map(|chain| (chain.start(), chain.end()))
        .collect();
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}
