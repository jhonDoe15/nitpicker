use super::super::catches::shapes::unwrap;
use super::kinds::tells_apart;
use super::names::{callee_name, last_name, member_name, names_log};
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

const LOG_METHODS: [&str; 7] = ["trace", "debug", "info", "warn", "error", "fatal", "log"];
const FUNCTIONS: [&str; 3] = ["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"];
pub const SHAPE_MEMBERS: [&str; 3] = ["message", "stack", "cause"];
pub const COLLECTING: [&str; 6] = ["push", "unshift", "concat", "add", "append", "set"];
static LOG_HELPER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^log(?:$|[A-Z_0-9])").expect("helper"));
static SAYS_LOG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#?log|Log").expect("says"));
static AND_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:And|Or)(?:[A-Z]|$)|_(?:and|or)_").expect("and"));
pub static CONVERTER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^(?:String|stringify|inspect|format|errorMessage|messageOf|errorToString|toError|asError|ensureError",
        r"|normalizeError|(?:to|as|get|format|extract|serialize|stringify|describe)\w*(?:Error|Message|String|Stack))$",
    ))
    .expect("converter")
});

pub struct Logs<'a, 'b, 's> {
    pub scopes: &'b Scopes<'a, 's>,
}

impl<'s> Logs<'_, '_, 's> {
    pub fn is_log(&self, call: Node<'s>) -> bool {
        self.call_logs(call, &mut Vec::new())
    }

    pub fn local_function(&self, call: Node<'s>) -> Option<Node<'s>> {
        let callee = unwrap(call.node("callee")?);
        if callee.is("Identifier") {
            let symbol = self.scopes.variable_named(callee)?;
            return self.scopes.defs(symbol).into_iter().find_map(|definition| {
                let node = definition.node;
                let function = match definition.kind {
                    DefKind::Variable => unwrap(node.node("init")?),
                    DefKind::FunctionName => node,
                    _ => return None,
                };
                (FUNCTIONS.contains(&function.kind()) && definition.name != callee).then_some(function)
            });
        }
        let own =
            callee.is("MemberExpression") && callee.node("object").is_some_and(|object| object.is("ThisExpression"));
        let name = member_name(callee).filter(|_| own)?;
        let body = call.ancestors().find(|node| node.is("ClassBody"))?;
        body.nodes("body").into_iter().find_map(|member| {
            let named = member
                .node("key")
                .and_then(|key| key.name())
                .is_some_and(|key| key.as_ref() == name);
            member
                .node("value")
                .filter(|value| named && FUNCTIONS.contains(&value.kind()) && !may_be_overridden(member, *value, &name))
        })
    }

    fn call_logs(&self, call: Node<'s>, seen: &mut Vec<u32>) -> bool {
        let Some(callee) = call.node("callee").map(unwrap) else {
            return false;
        };
        if callee.is("MemberExpression") && self.logger_call(callee) {
            return true;
        }
        if callee.is("Identifier") && self.is_debug_function(callee) {
            return true;
        }
        match self.local_function(call) {
            Some(function) => {
                if seen.contains(&function.start()) {
                    return true;
                }
                seen.push(function.start());
                let logs = self.function_logs(function, seen);
                seen.pop();
                logs
            }
            None => callee_name(call).is_some_and(|name| LOG_HELPER.is_match(&name) && !AND_WORD.is_match(&name)),
        }
    }

    fn logger_call(&self, callee: Node<'s>) -> bool {
        let Some(object) = callee.node("object") else {
            return false;
        };
        let Some(receiver) = last_name(object) else {
            return false;
        };
        let method = member_name(callee);
        if receiver == "console" {
            return true;
        }
        if receiver == "stderr" {
            return method.as_deref() == Some("write")
                && last_name(unwrap(object).node("object").unwrap_or(object)).as_deref() == Some("process");
        }
        let level = callee.flag("computed") || method.is_some_and(|name| LOG_METHODS.contains(&name.as_str()));
        level && (receiver == "debug" || names_log(&receiver))
    }

    fn is_debug_function(&self, callee: Node<'s>) -> bool {
        let Some(symbol) = self.scopes.variable_named(callee) else {
            return false;
        };
        self.scopes.defs(symbol).into_iter().any(|definition| {
            let factory = definition
                .node
                .node("init")
                .map(unwrap)
                .filter(|init| init.is("CallExpression"));
            factory
                .and_then(|init| init.node("callee"))
                .is_some_and(|maker| self.imports_debug(unwrap(maker)))
        })
    }

    fn imports_debug(&self, maker: Node<'s>) -> bool {
        let from_debug = |node: Node| node.text("value").as_deref() == Some("debug");
        if maker.is("CallExpression") {
            return callee_name(maker).as_deref() == Some("require")
                && maker.nodes("arguments").into_iter().any(from_debug);
        }
        let Some(symbol) = maker
            .is("Identifier")
            .then(|| self.scopes.variable_named(maker))
            .flatten()
        else {
            return false;
        };
        self.scopes.defs(symbol).into_iter().any(|definition| {
            let declaration = definition.node.parent().filter(|parent| parent.is("ImportDeclaration"));
            declaration
                .and_then(|parent| parent.node("source"))
                .is_some_and(from_debug)
        })
    }

    fn function_logs(&self, function: Node<'s>, seen: &mut Vec<u32>) -> bool {
        let Some(body) = function.node("body") else {
            return false;
        };
        if body.is("BlockStatement") {
            self.statement_logs(body, function, true, seen)
        } else {
            self.effect_logs(body, function, seen)
        }
    }

    pub fn branches_log(&self, branch: Node<'s>, within: Node<'s>) -> bool {
        self.statement_logs(branch, within, false, &mut Vec::new())
    }

    fn statement_logs(&self, statement: Node<'s>, within: Node<'s>, returns: bool, seen: &mut Vec<u32>) -> bool {
        match statement.kind() {
            "BlockStatement" => statement
                .nodes("body")
                .into_iter()
                .all(|each| self.statement_logs(each, within, returns, seen)),
            "ExpressionStatement" => statement
                .node("expression")
                .is_some_and(|value| self.effect_logs(value, within, seen)),
            "VariableDeclaration" => statement.nodes("declarations").into_iter().all(|declarator| {
                declarator
                    .node("init")
                    .is_none_or(|init| self.computes(init, within, seen))
            }),
            "IfStatement" => {
                let tested = !returns || statement.node("test").is_none_or(|test| !tells_apart(test, within));
                tested
                    && ["consequent", "alternate"]
                        .into_iter()
                        .filter_map(|key| statement.node(key))
                        .all(|branch| self.statement_logs(branch, within, returns, seen))
            }
            "ReturnStatement" => returns && statement.node("argument").is_none(),
            "EmptyStatement" => true,
            _ => false,
        }
    }

    fn computes(&self, value: Node<'s>, within: Node<'s>, seen: &mut Vec<u32>) -> bool {
        value
            .descendants()
            .into_iter()
            .filter(|node| node.is("CallExpression"))
            .all(|call| {
                let converts =
                    callee_name(call).is_some_and(|name| CONVERTER.is_match(&name) || name == "join" || name == "trim");
                converts || self.call_logs(call, seen) || self.collects_locally(call, within)
            })
    }

    fn effect_logs(&self, value: Node<'s>, within: Node<'s>, seen: &mut Vec<u32>) -> bool {
        let mut value = unwrap(value);
        while value.is("AwaitExpression")
            || (value.is("UnaryExpression") && value.text("operator").as_deref() == Some("void"))
        {
            let Some(inner) = value.node("argument") else {
                return false;
            };
            value = unwrap(inner);
        }
        match value.kind() {
            "CallExpression" => self.call_logs(value, seen) || self.collects_locally(value, within),
            "UpdateExpression" => value
                .node("argument")
                .is_some_and(|counted| self.declared_within(counted, within)),
            "AssignmentExpression" => value
                .node("left")
                .is_some_and(|left| self.declared_within(left, within)),
            _ => false,
        }
    }

    pub fn declared_within(&self, identifier: Node<'s>, within: Node<'s>) -> bool {
        let Some(symbol) = identifier
            .is("Identifier")
            .then(|| self.scopes.variable_named(identifier))
            .flatten()
        else {
            return false;
        };
        self.scopes
            .defs(symbol)
            .iter()
            .any(|definition| within.contains(definition.name))
    }

    pub fn collects_locally(&self, call: Node<'s>, within: Node<'s>) -> bool {
        let Some(callee) = call.node("callee").filter(|callee| callee.is("MemberExpression")) else {
            return false;
        };
        member_name(callee).is_some_and(|name| COLLECTING.contains(&name.as_str()))
            && callee
                .node("object")
                .is_some_and(|object| self.made_within(unwrap(object), within))
    }

    fn made_within(&self, identifier: Node<'s>, within: Node<'s>) -> bool {
        let fresh = |value: Node<'s>| match value.kind() {
            "NewExpression" => value.nodes("arguments").into_iter().map(unwrap).all(|argument| {
                is_literal(argument)
                    || self
                        .initial_value(argument, within)
                        .is_some_and(is_literal_or_empty_new)
            }),
            "CallExpression" => value.node("callee").map(unwrap).is_some_and(|callee| {
                let owner = callee.node("object").and_then(last_name);
                let name = member_name(callee);
                matches!(
                    (owner.as_deref(), name.as_deref()),
                    (Some("Array"), Some("from" | "of")) | (Some("Object"), Some("create"))
                )
            }),
            _ => is_literal(value),
        };
        self.initial_value(identifier, within).is_some_and(fresh)
    }

    fn initial_value(&self, identifier: Node<'s>, within: Node<'s>) -> Option<Node<'s>> {
        let symbol = identifier
            .is("Identifier")
            .then(|| self.scopes.variable_named(identifier))
            .flatten()?;
        let definition = self
            .scopes
            .defs(symbol)
            .into_iter()
            .find(|definition| within.contains(definition.name))?;
        let declarator = Some(definition.node).filter(|node| node.node("id") == Some(definition.name))?;
        declarator.node("init").map(unwrap)
    }
}

fn is_literal(value: Node) -> bool {
    ["Literal", "TemplateLiteral", "ArrayExpression", "ObjectExpression"].contains(&value.kind())
}

fn is_literal_or_empty_new(value: Node) -> bool {
    is_literal(value)
        || (value.is("NewExpression")
            && value
                .nodes("arguments")
                .into_iter()
                .all(|argument| is_literal(unwrap(argument))))
}

fn may_be_overridden(member: Node, function: Node, name: &str) -> bool {
    let body = function.node("body");
    let empty = body.is_some_and(|body| body.is("BlockStatement") && body.nodes("body").is_empty());
    let sealed = member.flag("static")
        || member.text("accessibility").as_deref() == Some("private")
        || member.node("key").is_some_and(|key| key.is("PrivateIdentifier"));
    let offered = member.text("accessibility").as_deref() == Some("protected") && !SAYS_LOG.is_match(name);
    offered || (empty && !sealed)
}
