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
    let Expression::CallExpression(call) = expression else {
        return None;
    };
    match &call.callee {
        Expression::Identifier(name) => Some(name.name.as_str()),
        Expression::StaticMemberExpression(member) => match &member.object {
            Expression::Identifier(object) if object.name == "React" => Some(member.property.name.as_str()),
            _ => None,
        },
        _ => None,
    }
}

fn only_sets(statement: &Statement, setters: &[&str]) -> bool {
    let Statement::ExpressionStatement(written) = statement else {
        return false;
    };
    callee(&written.expression).is_some_and(|name| setters.contains(&name))
}

fn setters<'e>(body: &'e FunctionBody) -> Vec<&'e str> {
    let declared = body.statements.iter().filter_map(|statement| match statement {
        Statement::VariableDeclaration(declaration) => Some(&declaration.declarations),
        _ => None,
    });
    let states = declared.flatten().filter(|declarator| {
        matches!(
            declarator.init.as_ref().and_then(callee),
            Some("useState" | "useReducer")
        )
    });
    let named = states.filter_map(|declarator| match &declarator.id {
        BindingPattern::ArrayPattern(pattern) => match pattern.elements.get(1)? {
            Some(BindingPattern::BindingIdentifier(name)) => Some(name.name.as_str()),
            _ => None,
        },
        _ => None,
    });
    named.collect()
}

fn long(body: &FunctionBody, setters: &[&str]) -> bool {
    let only = body.statements.iter().all(|statement| only_sets(statement, setters));
    let several = body.statements.len() >= 2 && !only;
    several || matches!(body.statements.first(), Some(Statement::TryStatement(_)))
}

pub fn function_of<'e, 'a>(expression: &'e Expression<'a>) -> Option<&'e FunctionBody<'a>> {
    match expression.without_parentheses() {
        Expression::ArrowFunctionExpression(arrow) => arrow.body.as_function_body(),
        Expression::FunctionExpression(function) => function.body.as_deref(),
        Expression::CallExpression(call) => call
            .arguments
            .first()
            .and_then(|first| function_of(first.as_expression()?)),
        _ => None,
    }
}

fn member(expression: &Expression, span: Span, setters: &[&str]) -> Option<Member> {
    let body = function_of(expression);
    let kind = match callee(expression) {
        Some("useState" | "useReducer") => Kind::State,
        Some("useRef") => Kind::Ref,
        Some("useCallback" | "useMemo") => Kind::Handler,
        _ if matches!(
            expression,
            Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
        ) =>
        {
            Kind::Handler
        }
        _ => return None,
    };
    let substantial = kind == Kind::Handler && body.is_some_and(|body| long(body, setters));
    Some(Member {
        kind,
        span,
        substantial,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Other {
    Declared,
    Hook,
    Return,
    Statement,
}

pub struct Rest {
    pub other: Other,
    pub span: Span,
}

fn hook_call(expression: &Expression) -> bool {
    callee(expression).is_some_and(is_hook)
}

fn is_hook(name: &str) -> bool {
    name.strip_prefix("use")
        .and_then(|rest| rest.chars().next())
        .is_some_and(char::is_uppercase)
}

pub fn members(body: &FunctionBody) -> (Vec<Member>, Vec<Rest>) {
    let setters = setters(body);
    let (mut found, mut rest) = (Vec::new(), Vec::new());
    for statement in &body.statements {
        match statement {
            Statement::VariableDeclaration(declaration) => {
                for declarator in &declaration.declarations {
                    let init = declarator.init.as_ref();
                    match init.and_then(|init| member(init, declarator.span, &setters)) {
                        Some(held) => found.push(held),
                        None => {
                            let hook = init.is_some_and(hook_call);
                            let other = if hook { Other::Hook } else { Other::Declared };
                            rest.push(Rest {
                                other,
                                span: declarator.span,
                            });
                        }
                    }
                }
            }
            Statement::ExpressionStatement(written)
                if matches!(callee(&written.expression), Some("useEffect" | "useLayoutEffect")) =>
            {
                found.push(Member {
                    kind: Kind::Effect,
                    span: written.span,
                    substantial: true,
                });
            }
            Statement::FunctionDeclaration(function) => {
                let substantial = function.body.as_deref().is_some_and(|body| long(body, &setters));
                found.push(Member {
                    kind: Kind::Handler,
                    span: function.span,
                    substantial,
                });
            }
            Statement::ReturnStatement(written) => rest.push(Rest {
                other: Other::Return,
                span: written.span,
            }),
            Statement::ExpressionStatement(written) if hook_call(&written.expression) => {
                rest.push(Rest {
                    other: Other::Hook,
                    span: written.span,
                });
            }
            other => rest.push(Rest {
                other: Other::Statement,
                span: other.span(),
            }),
        }
    }
    (found, rest)
}

pub fn unit_name(name: &str) -> bool {
    is_hook(name) || name.starts_with(|first: char| first.is_ascii_uppercase())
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
        let BindingPattern::BindingIdentifier(id) = &declarator.id else {
            return None;
        };
        Some((id.name.to_string(), function_of(declarator.init.as_ref()?)?))
    });
    named.collect()
}
