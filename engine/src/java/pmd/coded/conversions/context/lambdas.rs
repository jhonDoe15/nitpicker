//! The function a lambda stands for.
use super::relations::Types;
use crate::java::types::model::{ClassInfo, Method, Type, mentions};

pub struct Function<'i> {
    pub declaring: &'i ClassInfo,
    pub method: &'i Method,
    /// The type its results are converted to.
    pub returned: Option<Type>,
}

impl Function<'_> {
    /// PMD's `isContextDependent`: the result type names a type parameter of the method or its class.
    pub fn is_context_dependent(&self) -> bool {
        let own = self.method.type_parameters.iter();
        let mut names = own.chain(self.declaring.type_parameters.iter().map(|(name, _)| name));
        names.any(|name| mentions(&self.method.generic_returns, name))
    }
}

/// PMD's `getFunctionalMethod`.
pub fn function<'c>(types: &'c Types, lambda: u32) -> Option<Function<'c>> {
    let kind = types.reader.expected(types.source(lambda)?)?;
    let (declaring, method) = types.reader.index.functional_method(&kind.name())?;
    let returned = types.reader.function_type(&kind).map(|(_, returned)| returned);
    Some(Function {
        declaring,
        method,
        returned,
    })
}

/// The parameter that takes the argument at a position: an element of the last one in a variable number of arguments.
pub fn formal_at(method: &Method, position: usize) -> Option<&Type> {
    let formals = &method.generic_parameters;
    let last = formals.len().checked_sub(1)?;
    Some(match formals.get(position.min(last))? {
        Type::Array(element) if method.varargs && position >= last => element,
        formal => formal,
    })
}

/// The type the results of a lambda have to have. Where it is a type variable of the call the lambda is an argument
/// of, `R` in `Stream.map`, the type inferred for it.
pub fn wanted_result(types: &Types, lambda: u32) -> Option<Type> {
    let returned = function(types, lambda)?.returned?;
    let inferred = |name: &String| {
        let ctx = types.ctx;
        let call = types.source(ctx.parent(ctx.parent(lambda)?)?)?;
        let (resolved, _) = types.reader.call_formals(call)?;
        let is_own = resolved.method.type_parameters.contains(name);
        is_own
            .then(|| types.reader.call_map(&resolved, call, true).remove(name))
            .flatten()
    };
    match &returned {
        Type::Variable(name) => inferred(name).or(Some(returned)),
        _ => Some(returned),
    }
}

/// The lambda whose result an expression is.
pub fn returned_from(types: &Types, expression: u32) -> Option<u32> {
    let ctx = types.ctx;
    let parent = ctx.parent(expression)?;
    let lambda = match ctx.name(parent) {
        "LambdaExpression" => parent,
        "ReturnStatement" => ctx.enclosing(
            parent,
            &[
                "LambdaExpression",
                "MethodDeclaration",
                "ConstructorDeclaration",
                "Initializer",
            ],
        )?,
        _ => return None,
    };
    ctx.is(lambda, "LambdaExpression").then_some(lambda)
}
