use oxc_ast::ast::{
    BindingPattern, Declaration, ExportDefaultDeclarationKind, Expression, Function, FunctionBody, Statement,
};
use oxc_span::{GetSpan, Span};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    State,
    Ref,
    Handler,
    Effect,
}

pub struct Member {
    pub kind: Kind,
    pub span: Span,
    pub substantial: bool,
}

fn callee<'e>(expression: &'e Expression) -> Option<&'e str> {
    let Expression::CallExpression(call) = expression else { return None };
    match &call.callee {
        Expression::Identifier(name) => Some(name.name.as_str()),
        Expression::StaticMemberExpression(member) => match &member.object {
            Expression::Identifier(object) if object.name == "React" => Some(member.property.name.as_str()),
            _ => None,
        },
        _ => None,
    }
}

fn only_sets(statement: &Statement) -> bool {
    let Statement::ExpressionStatement(written) = statement else { return false };
    callee(&written.expression).is_some_and(|name| {
        name.strip_prefix("set").and_then(|rest| rest.chars().next()).is_some_and(char::is_uppercase)
    })
}

fn long(body: &FunctionBody) -> bool {
    let several = body.statements.len() >= 2 && !body.statements.iter().all(only_sets);
    several || matches!(body.statements.first(), Some(Statement::TryStatement(_)))
}

pub fn function_of<'e, 'a>(expression: &'e Expression<'a>) -> Option<&'e FunctionBody<'a>> {
    match expression.without_parentheses() {
        Expression::ArrowFunctionExpression(arrow) => arrow.body.as_function_body(),
        Expression::FunctionExpression(function) => function.body.as_deref(),
        Expression::CallExpression(call) => {
            call.arguments.first().and_then(|first| function_of(first.as_expression()?))
        }
        _ => None,
    }
}

fn member(expression: &Expression, span: Span) -> Option<Member> {
    let body = function_of(expression);
    let kind = match callee(expression) {
        Some("useState" | "useReducer") => Kind::State,
        Some("useRef") => Kind::Ref,
        Some("useCallback" | "useMemo") => Kind::Handler,
        _ if matches!(expression, Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)) => {
            Kind::Handler
        }
        _ => return None,
    };
    let substantial = kind == Kind::Handler && body.is_some_and(long);
    Some(Member { kind, span, substantial })
}

pub fn members(body: &FunctionBody) -> (Vec<Member>, Vec<Span>) {
    let (mut found, mut rest) = (Vec::new(), Vec::new());
    for statement in &body.statements {
        match statement {
            Statement::VariableDeclaration(declaration) => {
                for declarator in &declaration.declarations {
                    let held = declarator.init.as_ref().and_then(|init| member(init, declarator.span));
                    match held {
                        Some(held) => found.push(held),
                        None => rest.push(declarator.span),
                    }
                }
            }
            Statement::ExpressionStatement(written)
                if matches!(callee(&written.expression), Some("useEffect" | "useLayoutEffect")) =>
            {
                found.push(Member { kind: Kind::Effect, span: written.span, substantial: true });
            }
            Statement::FunctionDeclaration(function) => {
                let substantial = function.body.as_deref().is_some_and(long);
                found.push(Member { kind: Kind::Handler, span: function.span, substantial });
            }
            other => rest.push(other.span()),
        }
    }
    (found, rest)
}

pub fn unit_name(name: &str) -> bool {
    let hook = name.strip_prefix("use").and_then(|rest| rest.chars().next()).is_some_and(char::is_uppercase);
    hook || name.starts_with(|first: char| first.is_ascii_uppercase())
}

fn function_unit<'e, 'a>(function: &'e Function<'a>) -> Option<(String, &'e FunctionBody<'a>)> {
    Some((function.id.as_ref()?.name.to_string(), function.body.as_deref()?))
}

pub fn units<'e, 'a>(statement: &'e Statement<'a>) -> Vec<(String, &'e FunctionBody<'a>)> {
    let declaration = match statement {
        Statement::FunctionDeclaration(function) => return function_unit(function).into_iter().collect(),
        Statement::ExportDefaultDeclaration(export) => {
            return match &export.declaration {
                ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
                    function_unit(function).into_iter().collect()
                }
                _ => Vec::new(),
            };
        }
        Statement::VariableDeclaration(declaration) => declaration,
        Statement::ExportDeclaration(export) => match &export.declaration {
            Declaration::VariableDeclaration(declaration) => declaration,
            Declaration::FunctionDeclaration(function) => return function_unit(function).into_iter().collect(),
            _ => return Vec::new(),
        },
        _ => return Vec::new(),
    };
    let named = declaration.declarations.iter().filter_map(|declarator| {
        let BindingPattern::BindingIdentifier(id) = &declarator.id else { return None };
        Some((id.name.to_string(), function_of(declarator.init.as_ref()?)?))
    });
    named.collect()
}
