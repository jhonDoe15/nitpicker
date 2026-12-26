//! Which known object an expression stands for, such as a pool of `pg` or a class of the project.
use super::callee::Callee;
use super::makers;
use crate::typescript::outlived_timeout::wait::operand;
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use crate::typescript::outlived_timeout::world::names::Value;
use oxc_ast::AstKind;
use oxc_ast::ast::{TSType, TSTypeAnnotation, TSTypeName};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lib {
    Prisma,
    PrismaTx,
    PgPool,
    PgConnection,
    PgClient,
    MysqlPool,
    MysqlConnection,
    MysqlClient,
    TypeormSource,
    TypeormManager,
    TypeormRepository,
    TypeormRunner,
    Drizzle,
    DrizzleTx,
    Knex,
    KnexTx,
    MongoClient,
    MongoDb,
    MongoCollection,
    MongooseModel,
    Supabase,
    Resend,
    Nodemailer,
    Postmark,
    Twilio,
    Slack,
    Stripe,
    Queue,
    Redis,
    RedisClient,
    RedisLock,
    Redlock,
    Mutex,
    Semaphore,
    Release,
    OpenAi,
    Anthropic,
    Gemini,
    ToolLoop,
    Agent,
    ToolClient,
    Controller,
    /// An instance of a class of the project, which is where the thing was made.
    Own,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Thing<'w> {
    pub lib: Lib,
    /// The expression that makes it, or the class of an own object.
    pub made: At<'w>,
}

impl<'w> World<'w> {
    pub fn thing(&self, at: At<'w>) -> Option<Thing<'w>> {
        let at = at.awaited();
        if let Some(known) = self.things.borrow().get(&at.key()) {
            return *known;
        }
        if !self.step(1) {
            return None;
        }
        self.things.borrow_mut().insert(at.key(), None);
        let found = self.found_thing(at);
        match found {
            None if !self.given.borrow().is_empty() => self.things.borrow_mut().remove(&at.key()),
            found => self.things.borrow_mut().insert(at.key(), found),
        };
        found.or_else(|| self.given_thing(at))
    }

    /// What the call that is being followed passes for a parameter.
    fn given_thing(&self, at: At<'w>) -> Option<Thing<'w>> {
        let Value::Parameter { parameter, path } = self.value(at) else {
            return None;
        };
        let given = self.given.borrow();
        given
            .iter()
            .rev()
            .find(|(known, _)| *known == parameter && path.is_empty())
            .map(|(_, thing)| *thing)
    }

    fn found_thing(&self, at: At<'w>) -> Option<Thing<'w>> {
        if matches!(at.kind(), AstKind::ThisExpression(_)) {
            let class = at.ancestors().find(|above| matches!(above.kind(), AstKind::Class(_)))?;
            return self.of_class(Value::Code(class), class);
        }
        match self.value(at) {
            Value::Code(code) if code == at => self.made(code),
            Value::Code(code) => self.thing(code),
            Value::Parameter { parameter, path } => self.of_parameter(parameter, &path),
            _ => None,
        }
    }

    fn of_class(&self, class: Value<'w>, made: At<'w>) -> Option<Thing<'w>> {
        match class {
            Value::Package { package, path } => makers::class(&package, &path).map(|lib| Thing { lib, made }),
            Value::Global(name) if name == "AbortController" => Some(Thing {
                lib: Lib::Controller,
                made,
            }),
            Value::Code(class) if matches!(class.kind(), AstKind::Class(_)) => {
                let above = self.superclass(class).filter(|above| *above != Value::Code(class));
                match above.and_then(|above| self.of_class(above, made)) {
                    Some(known) if known.lib != Lib::Own => Some(known),
                    _ => Some(Thing {
                        lib: Lib::Own,
                        made: class,
                    }),
                }
            }
            _ => None,
        }
    }

    fn made(&self, code: At<'w>) -> Option<Thing<'w>> {
        match code.kind() {
            AstKind::NewExpression(_) => self.of_class(self.value(code.callee()?), code),
            AstKind::LogicalExpression(it) => self.thing(code.to(&it.right)).or_else(|| self.thing(code.to(&it.left))),
            AstKind::ConditionalExpression(it) => self
                .thing(code.to(&it.consequent))
                .or_else(|| self.thing(code.to(&it.alternate))),
            AstKind::AssignmentExpression(it) => self.thing(code.to(&it.right)),
            AstKind::PropertyDefinition(it) => self.typed(code, it.type_annotation.as_deref()?),
            AstKind::CallExpression(_) => self.of_call(code),
            _ => {
                let (object, name) = code.member()?;
                let owner = self.thing(object)?;
                match owner.lib {
                    Lib::Own => None,
                    lib => makers::property(lib, name).map(|lib| Thing { lib, made: owner.made }),
                }
            }
        }
    }

    fn of_call(&self, call: At<'w>) -> Option<Thing<'w>> {
        if let Some(work) = operand(self, call) {
            return self.thing(work);
        }
        match self.callee(call) {
            Callee::Package { package, path } => makers::call(&package, &path).map(|lib| Thing { lib, made: call }),
            Callee::Method { thing, names } => match names.as_slice() {
                [name] => makers::method(thing.lib, name).map(|lib| Thing { lib, made: call }),
                _ => None,
            },
            Callee::Own(function) => {
                let mut returned = Self::returned(function).into_iter();
                let found = returned.find_map(|value| self.thing(value));
                found.filter(|found| found.lib != Lib::Controller)
            }
            _ => None,
        }
    }

    /// The expressions that a function returns.
    pub fn returned(function: At<'w>) -> Vec<At<'w>> {
        let Some(body) = function.body() else { return Vec::new() };
        if !matches!(body.kind(), AstKind::FunctionBody(_)) {
            return vec![body.bare()];
        }
        let values = function.own().filter_map(|inner| match inner.kind() {
            AstKind::ReturnStatement(it) => it.argument.as_ref().map(|value| inner.to(value).bare()),
            _ => None,
        });
        values.collect()
    }

    fn of_parameter(&self, parameter: At<'w>, path: &[String]) -> Option<Thing<'w>> {
        let AstKind::FormalParameter(it) = parameter.kind() else {
            return None;
        };
        if !path.is_empty() {
            return None;
        }
        let typed = it
            .type_annotation
            .as_ref()
            .and_then(|annotation| self.typed(parameter, annotation));
        typed.or_else(|| self.lent(parameter))
    }

    /// `tx` of `prisma.$transaction((tx) => ..)`.
    fn lent(&self, parameter: At<'w>) -> Option<Thing<'w>> {
        let function = parameter.function()?;
        let call = function.up();
        if function.parameters().first() != Some(&parameter) || call.argument(0) != Some(function) {
            return None;
        }
        match self.callee(call) {
            Callee::Method { thing, names } => {
                let lib = makers::lent(thing.lib, names.last()?)?;
                Some(Thing { lib, made: call })
            }
            Callee::Own(lender) => {
                let given = lender.parameters().first().copied()?;
                let inner = self.calls_of(lender, given).into_iter().next();
                let handed = inner
                    .and_then(|inner| inner.argument(0))
                    .and_then(|handed| self.thing(handed));
                handed.or_else(|| self.of_callback_type(given))
            }
            _ => None,
        }
    }

    /// The type that `run: (tx: Prisma.TransactionClient) => Promise<T>` gives to what it is called with.
    fn of_callback_type(&self, callback: At<'w>) -> Option<Thing<'w>> {
        let AstKind::FormalParameter(it) = callback.kind() else {
            return None;
        };
        let TSType::TSFunctionType(written) = &it.type_annotation.as_ref()?.type_annotation else {
            return None;
        };
        self.typed(callback, written.params.items.first()?.type_annotation.as_ref()?)
    }

    /// Where a function calls one of its parameters.
    pub fn calls_of(&self, function: At<'w>, parameter: At<'w>) -> Vec<At<'w>> {
        let is_call = |inner: &At<'w>| matches!(inner.kind(), AstKind::CallExpression(_)) && self.step(1);
        let wanted = Value::Parameter {
            parameter,
            path: Vec::new(),
        };
        function
            .all()
            .filter(is_call)
            .filter(|call| call.callee().is_some_and(|callee| self.value(callee) == wanted))
            .collect()
    }

    fn typed(&self, place: At<'w>, annotation: &'w TSTypeAnnotation<'w>) -> Option<Thing<'w>> {
        self.of_type(place, &annotation.type_annotation)
    }

    fn of_type(&self, place: At<'w>, written: &'w TSType<'w>) -> Option<Thing<'w>> {
        match written {
            TSType::TSTypeReference(it) => {
                let (first, rest) = match &it.type_name {
                    TSTypeName::IdentifierReference(name) => (name, None),
                    TSTypeName::QualifiedName(name) => match &name.left {
                        TSTypeName::IdentifierReference(first) => (first, Some(name.right.name.as_str())),
                        _ => return None,
                    },
                    TSTypeName::ThisExpression(_) => return None,
                };
                let whole = self.value(place.to(&**first));
                let named = match rest {
                    Some(rest) => self.step_into(whole, rest)?,
                    None => whole,
                };
                self.of_class(named, place)
            }
            TSType::TSUnionType(it) => it.types.iter().find_map(|one| self.of_type(place, one)),
            _ => None,
        }
    }
}
