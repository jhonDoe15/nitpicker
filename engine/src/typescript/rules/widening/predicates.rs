//! `known-predicates` of the plugin: a call of a local one-parameter `(value: unknown) => value is T` predicate whose
//! argument's type is already assignable to `T`.
use super::annotations::bare;
use super::{OPEN, Widened};
use crate::typescript::rules::support::view::Node;
use crate::typescript::types::server::Type;

const FUNCTIONS: [&str; 3] = ["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"];

fn function_of(definition: Node) -> Option<Node> {
    if FUNCTIONS.contains(&definition.kind()) {
        return Some(definition);
    }
    let constant = definition.is("VariableDeclarator")
        && definition
            .parent()
            .is_some_and(|declaration| declaration.text("kind").as_deref() == Some("const"));
    definition
        .node("init")
        .filter(|init| constant && FUNCTIONS.contains(&init.kind()))
}

fn predicate_of(function: Node) -> Option<Node> {
    function
        .node("returnType")
        .and_then(|annotation| annotation.node("typeAnnotation"))
        .filter(|predicate| predicate.is("TSTypePredicate"))
}

fn is_unknown_predicate(function: Node) -> bool {
    let parameters = function.nodes("params");
    let [parameter] = parameters.as_slice() else {
        return false;
    };
    let unknown = parameter.is("Identifier")
        && parameter
            .node("typeAnnotation")
            .and_then(|annotation| annotation.node("typeAnnotation"))
            .is_some_and(|written| bare(written).is("TSUnknownKeyword"));
    let guards = predicate_of(function).is_some_and(|predicate| {
        !predicate.flag("asserts")
            && predicate
                .node("parameterName")
                .is_some_and(|name| name.is("Identifier") && name.name() == parameter.name())
    });
    unknown && guards
}

fn is_open(kind: &Type) -> bool {
    kind.flags & OPEN != 0
}

impl<'s> Widened<'_, '_, 's> {
    fn local_predicate(&self, call: Node<'s>) -> Option<Node<'s>> {
        let callee = call.node("callee").filter(|callee| callee.is("Identifier"))?;
        let symbol = self.scopes.find_by_name(&callee.name()?, callee)?;
        let definition = self.scopes.defs(symbol).into_iter().next()?.node;
        function_of(definition).filter(|function| is_unknown_predicate(*function))
    }

    fn asserted_type(&self, call: Node<'s>) -> Option<Node<'s>> {
        if call.list("arguments").len() != 1 {
            return None;
        }
        let predicate = predicate_of(self.local_predicate(call)?)?;
        predicate
            .node("typeAnnotation")
            .and_then(|annotation| annotation.node("typeAnnotation"))
    }
}

pub(super) fn known_predicate_call(widened: &Widened, call: Node) -> Option<String> {
    let argument = call.list("arguments").into_iter().next().flatten()?;
    let written = widened.asserted_type(call)?;
    let mut types = widened.types.borrow_mut();
    let given = types.type_at(argument.start(), argument.end())?;
    let target = types.type_at(written.start(), written.end())?;
    if is_open(&given) || is_open(&target) || !types.is_assignable(&given, &target) {
        return None;
    }
    let shown = types.type_text(&target);
    let (predicate, argument) = (widened.text_of(call.node("callee")?), widened.text_of(argument));
    Some(format!(
        "`{argument}` is already a `{shown}`, so `{predicate}` checks a value whose type TypeScript knows. Call the `unknown` type predicate where the value arrives unparsed (a request body, `JSON.parse`, a message) and pass the typed value on from there."
    ))
}
