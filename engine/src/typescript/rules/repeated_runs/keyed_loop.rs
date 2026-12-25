//! `keyed-loop.mts`: whether a loop over a `Map` reaches each group once, under the `Map`'s own key.
use super::invariance::{Repeat, open_repeat};
use crate::typescript::rules::security_values::{defs, variable_of};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const MAP_TYPES: [&str; 2] = ["Map", "ReadonlyMap"];
const MAX_DEPTH: usize = 4;

struct Env<'c, 'a, 's> {
    scopes: &'c Scopes<'a, 's>,
}

fn annotated(node: Option<Node>) -> Option<Node> {
    node?.node("typeAnnotation")
}

impl<'s> Env<'_, '_, 's> {
    fn definition(&self, identifier: Node<'s>) -> Option<(Node<'s>, Node<'s>)> {
        defs(self.scopes, identifier)
            .into_iter()
            .next()
            .map(|definition| (definition.node, definition.name))
    }

    fn aliased(&self, name: Node<'s>) -> Option<Node<'s>> {
        let (node, _) = self.definition(name)?;
        node.is("TSTypeAliasDeclaration")
            .then(|| node.node("typeAnnotation"))
            .flatten()
    }

    fn is_map_type(&self, written: Option<Node<'s>>, depth: usize) -> bool {
        let Some(name) = written
            .filter(|written| written.is("TSTypeReference"))
            .and_then(|written| written.node("typeName"))
        else {
            return false;
        };
        let Some(text) = name.name() else { return false };
        MAP_TYPES.contains(&text.as_ref()) || (depth < MAX_DEPTH && self.is_map_type(self.aliased(name), depth + 1))
    }

    fn return_type(&self, callee: Node<'s>) -> Option<Node<'s>> {
        if !callee.is("Identifier") {
            return None;
        }
        let (node, _) = self.definition(callee)?;
        if node.is("FunctionDeclaration") {
            return annotated(node.node("returnType"));
        }
        if !node.is("VariableDeclarator") {
            return None;
        }
        let written = annotated(node.node("id").and_then(|id| id.node("typeAnnotation")));
        if let Some(function) = written.filter(|written| written.is("TSFunctionType")) {
            return annotated(function.node("returnType"));
        }
        annotated(
            node.node("init")
                .filter(|init| init.is("ArrowFunctionExpression"))
                .and_then(|init| init.node("returnType")),
        )
    }

    fn is_map(&self, node: Node<'s>, depth: usize) -> bool {
        if depth > MAX_DEPTH {
            return false;
        }
        match node.kind() {
            "NewExpression" => node
                .node("callee")
                .is_some_and(|callee| callee.name().as_deref() == Some("Map")),
            "CallExpression" => node
                .node("callee")
                .is_some_and(|callee| self.is_map_type(self.return_type(callee), 0)),
            "Identifier" => {
                let Some((declared, name)) = self.definition(node) else {
                    return false;
                };
                if self.is_map_type(annotated(name.node("typeAnnotation")), 0) {
                    return true;
                }
                declared.is("VariableDeclarator")
                    && declared.node("id") == Some(name)
                    && declared.node("init").is_some_and(|init| self.is_map(init, depth + 1))
            }
            _ => false,
        }
    }

    fn loop_key(&self, repeat: Node<'s>) -> Option<Node<'s>> {
        if repeat.is("ForOfStatement") {
            let pattern = repeat.node("left")?.nodes("declarations").first()?.node("id")?;
            let right = repeat.node("right")?;
            return (pattern.is("ArrayPattern") && self.is_map(right, 0))
                .then(|| pattern.list("elements").first().copied().flatten())
                .flatten();
        }
        let call = repeat
            .parent()
            .filter(|call| repeat.is("ArrowFunctionExpression") && call.is("CallExpression"))?;
        let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"))?;
        let each = callee
            .node("property")
            .is_some_and(|property| property.name().as_deref() == Some("forEach"));
        let map = callee.node("object").is_some_and(|object| self.is_map(object, 0));
        (each && map).then(|| repeat.nodes("params").get(1).copied()).flatten()
    }
}

pub fn is_once_per_map_key<'s>(scopes: &Scopes<'_, 's>, repeat: Repeat<'s>, target: Node<'s>, key: Node<'s>) -> bool {
    let env = Env { scopes };
    let Some(loop_key) = env.loop_key(repeat.node).filter(|found| found.is("Identifier")) else {
        return false;
    };
    if !key.is("Identifier")
        || !env.definition(key).is_some_and(|(_, name)| name == loop_key)
        || !target.is("Identifier")
    {
        return false;
    }
    let reassigned = variable_of(scopes, key).is_some_and(|symbol| {
        scopes
            .references(symbol)
            .into_iter()
            .any(|reference| reference.write && reference.identifier != loop_key)
    });
    if reassigned {
        return false;
    }
    let Some((_, declared)) = env.definition(target) else {
        return false;
    };
    open_repeat(repeat.node).is_none_or(|enclosing| enclosing.node.contains(declared))
}
