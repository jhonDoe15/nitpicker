//! Results that PMD types with a captured wildcard.
use super::super::super::eval::Machine;
use crate::java::fields::Fields;
use crate::java::types::expr::Call;
use crate::java::types::model::Type;
use crate::java::types::scope::Resolver;
use tree_sitter::Node;

fn match_variable(pattern: &Type, actual: &Type, target: &Type) -> Option<String> {
    if actual == target {
        return match pattern {
            Type::Variable(name) => Some(name.clone()),
            _ => None,
        };
    }
    match (pattern, actual) {
        (Type::Class(_, p_args), Type::Class(_, a_args)) => p_args
            .iter()
            .zip(a_args)
            .find_map(|(p, a)| match_variable(p, a, target)),
        (Type::Array(p), Type::Array(a)) => match_variable(p, a, target),
        (Type::Bounded(_, p), Type::Bounded(_, a)) => match_variable(p, a, target),
        _ => None,
    }
}

/// The declared bound of a type parameter of `owner`.
fn parameter_bound(resolver: &Resolver, owner: &str, at: usize) -> Option<Type> {
    let (_, bound) = resolver.index.get(owner)?.type_parameters.get(at)?;
    Some(bound.clone())
}

fn parameter_position(resolver: &Resolver, owner: &str, variable: &str) -> Option<usize> {
    let parameters = &resolver.index.get(owner)?.type_parameters;
    parameters.iter().position(|(known, _)| known == variable)
}

/// The bound of the type parameter that `wanted` fills in the type of a receiver.
fn filled_bound(resolver: &Resolver, receiver: Option<&Type>, wanted: &Type) -> Option<Type> {
    let Some(Type::Class(name, given)) = receiver else {
        return None;
    };
    let at = given.iter().position(|argument| argument == wanted)?;
    parameter_bound(resolver, name, at)
}

/// Traces a captured wildcard through chained generic calls (e.g. `s.list().get(0)` on `Arr<? super FileInputStream>`)
/// to find the declared upper bound of the originating type parameter.
fn origin_bound(resolver: &Resolver, expr: Node, target: &Type, depth: usize) -> Option<Type> {
    if depth > 8 || expr.kind() != "method_invocation" {
        return None;
    }
    let call = resolver.resolve_call(expr)?;
    let actual = resolver.type_of(expr)?;
    let variable = match_variable(&call.method.generic_returns, &actual, target)?;
    if let Some(object) = expr.field("object") {
        let deeper = origin_bound(resolver, object, target, depth + 1);
        let deeper = deeper.filter(|bound| *bound != Type::class("java.lang.Object"));
        let found = deeper.or_else(|| filled_bound(resolver, resolver.type_of(object).as_ref(), target));
        if found.is_some() {
            return found;
        }
    }
    let at = parameter_position(resolver, &call.declaring, &variable)?;
    parameter_bound(resolver, &call.declaring, at)
}

fn element_at(kind: Type, depth: usize) -> Option<Type> {
    (0..depth).try_fold(kind, |kind, _| match kind {
        Type::Array(element) => Some(*element),
        _ => None,
    })
}

/// A method call, or the element of an array it returns.
struct Returned<'r, 't> {
    resolver: &'r Resolver<'r>,
    source: Node<'t>,
    call: Option<Call>,
    /// The type variable the method declares as its result.
    variable: Option<String>,
    receiver: Option<Type>,
}

impl Returned<'_, '_> {
    /// The wildcard the receiver gives for the type variable of the result.
    fn given(&self) -> Option<Type> {
        let (call, variable) = (self.call.as_ref()?, self.variable.as_ref()?);
        let receiver = self.receiver.as_ref()?;
        let Type::Class(name, given) = receiver else {
            return None;
        };
        let index = self.resolver.index;
        let found = if *name == call.declaring {
            given.get(parameter_position(self.resolver, name, variable)?).cloned()
        } else {
            index.member_map(receiver, &call.declaring).get(variable).cloned()
        };
        found.filter(Type::is_wildcard)
    }

    /// The declared bound of the type parameter a wildcard fills.
    fn bound(&self, wildcard: &Type) -> Type {
        let object = Type::class("java.lang.Object");
        let origin = self
            .source
            .field("object")
            .and_then(|object| origin_bound(self.resolver, object, wildcard, 0));
        let declared = || {
            let (call, variable) = (self.call.as_ref()?, self.variable.as_ref()?);
            let at = parameter_position(self.resolver, &call.declaring, variable)?;
            parameter_bound(self.resolver, &call.declaring, at)
        };
        origin
            .filter(|bound| *bound != object)
            .or_else(|| filled_bound(self.resolver, self.receiver.as_ref(), wildcard))
            .or_else(declared)
            .unwrap_or(object)
    }
}

impl Machine<'_, '_> {
    /// For a method call (or array element of one) whose result PMD types with a captured wildcard (`list.get(0)` on a
    /// `List<? extends Closeable>`, `s.list().get(0)`, `s.arr()[0]`): the wildcard, and the declared bound of the type
    /// parameter it fills.
    pub fn captured_result(&self, call: u32) -> Option<(Type, Type)> {
        let nodes = &self.tree.nodes;
        let (mut base, mut depth) = (call, 0);
        while nodes[base as usize].name == "ArrayAccess" {
            base = *nodes[base as usize].children.first()?;
            depth += 1;
        }
        let node = &nodes[base as usize];
        let source = node.source.filter(|_| node.name == "MethodCall")?;
        let resolver = self.wildcards.get_or_init(|| self.resolver.wildcards());
        let call = resolver.resolve_call(source);
        let returned = call
            .as_ref()
            .and_then(|call| element_at(call.method.generic_returns.clone(), depth));
        let result = Returned {
            resolver,
            source,
            call,
            variable: match returned {
                Some(Type::Variable(variable)) => Some(variable),
                _ => None,
            },
            receiver: source.field("object").and_then(|object| resolver.type_of(object)),
        };
        let own = resolver.type_of(source).and_then(|kind| element_at(kind, depth));
        let own = own.filter(|kind| matches!(kind, Type::Bounded(..) | Type::Wildcard));
        let found = own.or_else(|| result.given())?;
        let bound = result.bound(&found);
        Some((found, bound))
    }
}
