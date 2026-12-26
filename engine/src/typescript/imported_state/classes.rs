//! Whether a write changes a plain field of a class of the project, on the class or on an instance of it.
use super::exports::{self, Declared, Key};
use super::values::{Rest, value};
use super::writes::Change;
use crate::typescript::resolve::Modules;
use crate::typescript::row_fetches::find::Module;
use oxc_ast::ast::{
    Argument, AssignmentTarget, CallExpression, Class, ClassElement, Expression, Function, MethodDefinitionKind,
};
use oxc_ast::ast::{PropertyDefinitionType, Statement};
use oxc_ast_visit::{Visit, walk};
use std::path::Path;

#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Static,
    Instance,
}

/// Calls and decorators that make writes to a field the way a store is used.
const OBSERVING: [&str; 8] = [
    "makeAutoObservable",
    "makeObservable",
    "extendObservable",
    "observable",
    "reactive",
    "shallowReactive",
    "proxy",
    "tracked",
];

fn observes(expression: &Expression) -> bool {
    let named = match expression.get_inner_expression() {
        Expression::CallExpression(call) => return observes(&call.callee),
        Expression::Identifier(identifier) => Some(identifier.name.as_str()),
        other => other.as_member_expression().and_then(|member| {
            if observes(member.object()) {
                return member
                    .object()
                    .get_identifier_reference()
                    .map(|owner| owner.name.as_str());
            }
            member.static_property_name().and_then(oxc_str::JSStr::as_str)
        }),
    };
    named.is_some_and(|name| OBSERVING.contains(&name))
}

/// Packages whose decorators only describe a field.
const DESCRIBING: [&str; 2] = ["class-validator", "class-transformer"];
const RUNES: [&str; 2] = ["$state", "$derived"];

/// Whether a field decorator is known to leave writes alone: it comes from a validation library, or from a module of
/// the project that builds on one.
fn is_harmless(module: Module, decorator: &Expression) -> bool {
    let named = match decorator.get_inner_expression() {
        Expression::CallExpression(call) => return is_harmless(module, &call.callee),
        other => other.get_identifier_reference(),
    };
    let Some((source, _)) = named.and_then(|name| module.import(name.name.as_str())) else {
        return false;
    };
    if DESCRIBING.contains(&source) {
        return true;
    }
    let file = Modules::shared().followed(source, Path::new(module.path));
    let text = file.and_then(|file| crate::engine::encoding::read_typescript(file).ok());
    text.is_some_and(|text| {
        DESCRIBING
            .iter()
            .any(|package| text.contains(&format!("'{package}'")) || text.contains(&format!("\"{package}\"")))
    })
}

/// A Svelte rune, such as `$state(0)` or `$state.raw([])`: the field is made to be written and watched.
fn is_rune(value: &Expression) -> bool {
    let Expression::CallExpression(call) = value.get_inner_expression() else {
        return false;
    };
    let callee = call.callee.get_inner_expression();
    let owner = callee.as_member_expression().map_or(callee, |member| member.object());
    owner
        .get_identifier_reference()
        .is_some_and(|name| RUNES.contains(&name.name.as_str()))
}

fn field<'v, 'a>(value: Option<&'v Expression<'a>>) -> Member<'v, 'a> {
    if value.is_some_and(is_rune) {
        Member::Guarded
    } else {
        Member::Field(value)
    }
}

/// What the constructor does with `this`.
#[derive(Default)]
struct Built<'v, 'a> {
    fields: Vec<(&'v str, &'v Expression<'a>)>,
    /// `this` is handed to a call that makes a store of it.
    handed_over: bool,
}

impl<'a> Built<'_, 'a> {
    fn of<'v>(constructor: &'v Function<'a>) -> Built<'v, 'a> {
        let mut built = Built::default();
        for statement in constructor.body.iter().flat_map(|body| &body.statements) {
            let Statement::ExpressionStatement(statement) = statement else {
                continue;
            };
            if let Expression::AssignmentExpression(assignment) = &statement.expression
                && let AssignmentTarget::StaticMemberExpression(member) = &assignment.left
                && matches!(member.object, Expression::ThisExpression(_))
            {
                built.fields.push((member.property.name.as_str(), &assignment.right));
            }
        }
        let mut handed = Handed(false);
        handed.visit_function(constructor, oxc_syntax::scope::ScopeFlags::Function);
        built.handed_over = handed.0;
        built
    }
}

struct Handed(bool);

impl<'a> Visit<'a> for Handed {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let this = |argument: &Argument| matches!(argument.as_expression(), Some(Expression::ThisExpression(_)));
        self.0 = self.0 || observes(&call.callee) && call.arguments.iter().any(this);
        walk::walk_call_expression(self, call);
    }
}

enum Member<'v, 'a> {
    Field(Option<&'v Expression<'a>>),
    /// An accessor, a method or a watched field: the class decides what a write does.
    Guarded,
}

fn declared<'v, 'a>(module: Module, class: &'v Class<'a>, side: Side, name: &str) -> Option<Member<'v, 'a>> {
    let is_static = side == Side::Static;
    let mut found = None;
    for element in &class.body.body {
        match element {
            ClassElement::PropertyDefinition(property)
                if property.r#static == is_static
                    && property.key.static_name().is_some_and(|key| key == name)
                    && property.r#type == PropertyDefinitionType::PropertyDefinition =>
            {
                let harmless = property
                    .decorators
                    .iter()
                    .all(|each| is_harmless(module, &each.expression));
                found = Some(if harmless {
                    field(property.value.as_ref())
                } else {
                    Member::Guarded
                });
            }
            ClassElement::MethodDefinition(method)
                if method.r#static == is_static && method.key.static_name().is_some_and(|key| key == name) =>
            {
                return Some(Member::Guarded);
            }
            ClassElement::AccessorProperty(accessor)
                if accessor.r#static == is_static && accessor.key.static_name().is_some_and(|key| key == name) =>
            {
                return Some(Member::Guarded);
            }
            ClassElement::MethodDefinition(method)
                if !is_static && method.kind == MethodDefinitionKind::Constructor =>
            {
                let parameter = method.value.params.items.iter().any(|each| {
                    (each.accessibility.is_some() || each.readonly)
                        && each.pattern.get_binding_identifier().is_some_and(|id| id.name == name)
                });
                let assigned = Built::of(&method.value)
                    .fields
                    .iter()
                    .find(|(field, _)| *field == name)
                    .map(|f| f.1);
                if parameter || assigned.is_some() {
                    found = if assigned.is_some_and(is_rune) {
                        Some(Member::Guarded)
                    } else {
                        found.or(Some(Member::Field(assigned)))
                    };
                }
            }
            _ => {}
        }
    }
    found
}

fn watched(class: &Class) -> bool {
    class.decorators.iter().any(|each| observes(&each.expression))
        || class.body.body.iter().any(|element| match element {
            ClassElement::MethodDefinition(method) if method.kind == MethodDefinitionKind::Constructor => {
                Built::of(&method.value).handed_over
            }
            _ => false,
        })
}

/// The member `name` of the class or of the classes of the project it extends; `None` when a library class or no
/// class of them declares it.
fn found(module: Module, class: &Class, side: Side, rest: Rest, at: &Key) -> Option<Key> {
    let name = match rest.path.first() {
        Some(step) => step.as_deref(),
        None => match rest.change {
            Change::Property(name) => name.as_deref(),
            _ => None,
        },
    }?;
    match declared(module, class, side, name) {
        Some(Member::Guarded) => None,
        Some(Member::Field(initial)) => match rest.path.first() {
            None => Some(at.clone()),
            Some(_) => value(module, initial?, rest.inside(), at.clone()),
        },
        None => {
            let Expression::Identifier(parent) = class.heritage.as_ref()?.expression.get_inner_expression() else {
                return None;
            };
            exports::local(module, &parent.name, rest.depth, &mut |home, above, _| match above {
                Declared::Class(above) if !watched(above) => {
                    let deeper = Rest {
                        depth: rest.depth + 1,
                        ..rest
                    };
                    found(home, above, side, deeper, at)
                }
                _ => None,
            })
        }
    }
}

/// Whether every class this one extends is a class of the project.
fn own(module: Module, class: &Class, depth: usize) -> bool {
    let Some(parent) = class.heritage.as_ref().map(|heritage| &heritage.expression) else {
        return true;
    };
    let Expression::Identifier(parent) = parent.get_inner_expression() else {
        return false;
    };
    let mut answer = false;
    exports::local(module, &parent.name, depth, &mut |home, above, _| {
        if let Declared::Class(above) = above {
            answer = !watched(above) && depth < 8 && own(home, above, depth + 1);
        }
        None
    });
    answer
}

pub fn member(module: Module, class: &Class, side: Side, rest: Rest, at: Key) -> Option<Key> {
    if watched(class) || !own(module, class, 0) {
        return None;
    }
    let whole = rest.path.is_empty() && matches!(rest.change, Change::Merge);
    if whole {
        return (side == Side::Instance).then_some(at);
    }
    if rest.path.is_empty() && matches!(rest.change, Change::Method(_)) {
        return None;
    }
    found(module, class, side, rest, &at)
}
