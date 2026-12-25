//! The calls of one file that create an application, and those that connect a microservice to it.
use super::modules::class_name;
use crate::typescript::ParsedFile;
use oxc_ast::ast::{
    Argument, ArrowFunctionExpression, BindingPattern, CallExpression, Expression, Function, ObjectPropertyKind,
    VariableDeclarator,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::GetSpan;
use oxc_syntax::scope::ScopeFlags;

/// A call of `NestFactory.create` or `NestFactory.createMicroservice`.
pub struct Created {
    pub place: (usize, usize),
    /// The root module, as the file writes it.
    pub root: Option<String>,
    pub is_microservice: bool,
}

/// Which pipes of the application a connected microservice takes over.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Takes {
    None,
    All,
    /// Those registered when it is connected, while `useGlobalPipes` comes after that in the same function.
    Earlier,
    /// The settings are not written out, or a pipe is set on the connected microservice itself.
    Unknown,
}

pub struct Connection {
    pub place: (usize, usize),
    pub takes: Takes,
}

#[derive(Default)]
pub struct Calls {
    pub created: Vec<Created>,
    pub connected: Vec<Connection>,
}

struct Connect {
    start: u32,
    target: String,
    kept_in: Option<String>,
    takes: Takes,
    is_deferred: bool,
}

#[derive(Default)]
struct Body {
    connects: Vec<Connect>,
    /// The object and the start of each `useGlobalPipes` call.
    registers: Vec<(String, u32)>,
}

struct Reader<'p, 'a> {
    parsed: &'p ParsedFile<'a>,
    bodies: Vec<Body>,
    calls: Calls,
}

fn member<'a, 'b>(call: &'b CallExpression<'a>) -> Option<(&'b Expression<'a>, &'b str)> {
    match &call.callee {
        Expression::StaticMemberExpression(member) => Some((&member.object, member.property.name.as_str())),
        _ => None,
    }
}

fn written(object: &Expression) -> String {
    match object.get_inner_expression() {
        Expression::Identifier(name) => name.name.to_string(),
        _ => String::new(),
    }
}

/// What the second argument of `connectMicroservice` says, and whether the set-up waits for the start.
fn hybrid(argument: Option<&Argument>) -> (Takes, bool) {
    let Some(argument) = argument else {
        return (Takes::None, false);
    };
    let Some(Expression::ObjectExpression(object)) = argument.as_expression() else {
        return (Takes::Unknown, false);
    };
    let (mut takes, mut is_deferred) = (Takes::None, false);
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return (Takes::Unknown, false);
        };
        let value = match &property.value {
            Expression::BooleanLiteral(value) => Some(value.value),
            _ => None,
        };
        match property.key.static_name().as_ref().and_then(|name| name.as_str()) {
            Some("inheritAppConfig") => {
                takes = value.map_or(Takes::Unknown, |on| if on { Takes::All } else { Takes::None });
            }
            Some("deferInitialization") => is_deferred = value != Some(false),
            _ => {}
        }
    }
    (takes, is_deferred)
}

impl<'a> Reader<'_, 'a> {
    fn place(&self, at: u32) -> (usize, usize) {
        let lines = &self.parsed.lines;
        (
            lines.line(at) as usize,
            lines.column_utf16(self.parsed.text, at) as usize + 1,
        )
    }

    fn call(&mut self, call: &CallExpression<'a>) {
        let Some((object, name)) = member(call) else { return };
        let body = self.bodies.last_mut().expect("body");
        match name {
            "create" | "createMicroservice" if written(object) == "NestFactory" => {
                let root = call
                    .arguments
                    .first()
                    .and_then(Argument::as_expression)
                    .and_then(class_name);
                let is_microservice = name == "createMicroservice";
                let place = self.place(call.span().start);
                self.calls.created.push(Created {
                    place,
                    root,
                    is_microservice,
                });
            }
            "connectMicroservice" => {
                let (takes, is_deferred) = hybrid(call.arguments.get(1));
                let target = written(object);
                body.connects.push(Connect {
                    start: call.span().start,
                    target,
                    kept_in: None,
                    takes,
                    is_deferred,
                });
            }
            "useGlobalPipes" => {
                body.registers.push((written(object), call.span().start));
                if let Expression::CallExpression(inner) = object.get_inner_expression() {
                    let start = inner.span().start;
                    let own = body.connects.iter_mut().filter(|one| one.start == start);
                    own.for_each(|one| one.takes = Takes::Unknown);
                }
            }
            _ => {}
        }
    }

    fn close(&mut self) {
        let body = self.bodies.pop().expect("body");
        for one in body.connects {
            let has_own = one
                .kept_in
                .as_ref()
                .is_some_and(|kept| body.registers.iter().any(|(on, _)| on == kept));
            let on_target = body.registers.iter().filter(|(on, _)| *on == one.target);
            let is_late =
                on_target.clone().any(|(_, at)| *at > one.start) && on_target.clone().all(|(_, at)| *at > one.start);
            let takes = match one.takes {
                _ if has_own => Takes::Unknown,
                Takes::All if is_late && !one.is_deferred => Takes::Earlier,
                takes => takes,
            };
            self.calls.connected.push(Connection {
                place: self.place(one.start),
                takes,
            });
        }
    }
}

impl<'a> Visit<'a> for Reader<'_, 'a> {
    fn visit_function(&mut self, function: &Function<'a>, flags: ScopeFlags) {
        self.bodies.push(Body::default());
        walk::walk_function(self, function, flags);
        self.close();
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        self.bodies.push(Body::default());
        walk::walk_arrow_function_expression(self, arrow);
        self.close();
    }

    fn visit_variable_declarator(&mut self, declarator: &VariableDeclarator<'a>) {
        walk::walk_variable_declarator(self, declarator);
        let (BindingPattern::BindingIdentifier(name), Some(init)) = (&declarator.id, &declarator.init) else {
            return;
        };
        let start = init.get_inner_expression().span().start;
        let body = self.bodies.last_mut().expect("body");
        let kept = body.connects.iter_mut().filter(|one| one.start == start);
        kept.for_each(|one| one.kept_in = Some(name.name.to_string()));
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        walk::walk_call_expression(self, call);
        self.call(call);
    }
}

pub fn calls(parsed: &ParsedFile) -> Calls {
    let mut reader = Reader {
        parsed,
        bodies: vec![Body::default()],
        calls: Calls::default(),
    };
    reader.visit_program(parsed.program);
    reader.close();
    reader.calls
}
