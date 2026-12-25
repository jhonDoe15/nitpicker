//! Code that runs for a container when it builds a service: a factory given to a registration call
//! (`toDynamicValue`, `asFunction`), a `useFactory` provider, a `factory` option of typedi, and the project
//! functions those registrations name. A lookup there is the allowed form.
use super::container_apis::{
    is_factory_holder_name, is_factory_holder_symbol, is_registration_name, is_registration_symbol,
};
use super::lookup_sites::{is_string_literal_like, member_name_node};
use super::shapes::{
    Mode, aliased_symbol_at, depth_first, functions_of, functions_of_symbol, includes, is_call_like,
    is_reference_expression, is_wrapper, unwrap_expression,
};
use super::{Key, Locator, key, project_sources};
use crate::typescript::rules::effects::flow::{is_class_like, is_function_like};
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::nodes::ROOT;
use crate::typescript::types::tables::kind as k;
use std::collections::HashSet;

const PASSING_OPERATORS: [u32; 3] = [k::QUESTION_QUESTION_TOKEN, k::BAR_BAR_TOKEN, k::COMMA_TOKEN];
const REGISTRATION_PROPERTY: &str = "useFactory";
const FACTORY_PROPERTY: &str = "factory";
const REGISTRATION_WORDS: [&str; 9] = [
    REGISTRATION_PROPERTY,
    FACTORY_PROPERTY,
    "toDynamicValue",
    "toFactory",
    "toProvider",
    "onActivation",
    "asFunction",
    "asClass",
    "asValue",
];

pub struct Registrations<'t> {
    pub types: &'t mut Types,
    pub state: &'t mut Locator,
}

fn property_key(name: &At) -> Option<String> {
    name.text()
        .filter(|_| name.is(k::IDENTIFIER) || is_string_literal_like(name))
}

fn callee_name(call: &At) -> Option<At> {
    let callee = unwrap_expression(&call.child("expression")?);
    if callee.is(k::IDENTIFIER) {
        Some(callee)
    } else {
        member_name_node(&callee)
    }
}

fn is_registration_call(types: &mut Types, call: &At) -> bool {
    let Some(name) = callee_name(call).filter(|name| name.text().is_some_and(|text| is_registration_name(&text)))
    else {
        return false;
    };
    let symbol = aliased_symbol_at(types, &name);
    is_registration_symbol(types, symbol.as_deref())
}

fn is_factory_holder_argument(types: &mut Types, literal: &At) -> bool {
    let Some(call) = literal
        .parent()
        .filter(|call| call.is(k::CALL_EXPRESSION) && includes(&call.listed("arguments"), literal))
    else {
        return false;
    };
    let Some(name) = callee_name(&call).filter(|name| name.text().is_some_and(|text| is_factory_holder_name(&text)))
    else {
        return false;
    };
    let symbol = aliased_symbol_at(types, &name);
    is_factory_holder_symbol(types, symbol.as_deref())
}

fn is_registration_key(types: &mut Types, property: &At) -> bool {
    let key = property.child("name").and_then(|name| property_key(&name));
    let Some(literal) = property
        .parent()
        .filter(|parent| parent.is(k::OBJECT_LITERAL_EXPRESSION))
    else {
        return false;
    };
    match key.as_deref() {
        Some(REGISTRATION_PROPERTY) => true,
        Some(FACTORY_PROPERTY) => is_factory_holder_argument(types, &literal),
        _ => false,
    }
}

fn is_registration_point(types: &mut Types, holder: &At, child: &At) -> bool {
    if holder.is(k::PROPERTY_ASSIGNMENT) {
        return holder
            .child("initializer")
            .is_some_and(|initializer| initializer.same(child))
            && is_registration_key(types, holder);
    }
    holder.is(k::CALL_EXPRESSION) && includes(&holder.listed("arguments"), child) && is_registration_call(types, holder)
}

fn passes_through(holder: &At, child: &At) -> bool {
    if is_call_like(holder) {
        return includes(&holder.listed("arguments"), child);
    }
    match holder.kind() {
        k::CONDITIONAL_EXPRESSION => !holder.child("condition").is_some_and(|condition| condition.same(child)),
        k::BINARY_EXPRESSION => holder
            .child("operatorToken")
            .is_some_and(|operator| PASSING_OPERATORS.contains(&operator.kind())),
        _ => is_wrapper(holder),
    }
}

fn climbs_to_registration(types: &mut Types, start: &At) -> bool {
    let mut child = start.clone();
    while let Some(holder) = child.parent() {
        if is_registration_point(types, &holder, &child) {
            return true;
        }
        if !passes_through(&holder, &child) {
            return false;
        }
        child = holder;
    }
    false
}

fn is_registered_literal(types: &mut Types, function: &At) -> bool {
    if function.is(k::METHOD_DECLARATION)
        && function
            .parent()
            .is_some_and(|parent| parent.is(k::OBJECT_LITERAL_EXPRESSION))
    {
        return is_registration_key(types, function);
    }
    climbs_to_registration(types, function)
}

fn registered_expressions(types: &mut Types, node: &At) -> Vec<At> {
    match node.kind() {
        k::PROPERTY_ASSIGNMENT if is_registration_key(types, node) => node.child("initializer").into_iter().collect(),
        k::SHORTHAND_PROPERTY_ASSIGNMENT if is_registration_key(types, node) => vec![node.clone()],
        k::CALL_EXPRESSION if is_registration_call(types, node) => node.listed("arguments"),
        _ => Vec::new(),
    }
}

fn functions_referenced_by(types: &mut Types, expression: &At) -> Vec<At> {
    if expression.is(k::SHORTHAND_PROPERTY_ASSIGNMENT) {
        let symbol = types.shorthand_value_symbol(&expression.handle());
        return functions_of_symbol(types, symbol, Mode::Reference);
    }
    let inner = unwrap_expression(expression);
    if is_reference_expression(&inner) {
        functions_of(types, &inner, Mode::Reference)
    } else {
        Vec::new()
    }
}

fn referenced_functions(types: &mut Types, expression: At) -> Vec<At> {
    let mut found = Vec::new();
    let mut pending = vec![expression];
    let mut next = 0;
    while next < pending.len() {
        let current = pending[next].clone();
        next += 1;
        found.extend(functions_referenced_by(types, &current));
        let inner = if current.is(k::SHORTHAND_PROPERTY_ASSIGNMENT) {
            current
        } else {
            unwrap_expression(&current)
        };
        if inner.is(k::CALL_EXPRESSION) {
            pending.extend(inner.listed("arguments"));
        }
    }
    found
}

fn mentions_registration(text: &str) -> bool {
    REGISTRATION_WORDS.iter().any(|word| text.contains(word))
}

impl Registrations<'_> {
    /// `collectRegistered`: the project functions and classes that registrations name, over the whole program.
    fn collect_registered(&mut self) -> HashSet<Key> {
        let mut found = HashSet::new();
        for path in project_sources(self.types, mentions_registration) {
            let Some(table) = self.types.table_of(&path) else {
                continue;
            };
            let root = At {
                table,
                path: path.as_str().into(),
                index: ROOT,
            };
            for node in depth_first(&root) {
                for expression in registered_expressions(self.types, &node) {
                    found.extend(referenced_functions(self.types, expression).iter().map(key));
                }
            }
            if path != self.types.file() {
                self.types.session.release_table(&path);
            }
        }
        found
    }

    fn is_registered(&mut self, function: &At) -> bool {
        if self.state.registered.is_none() {
            self.state.registered = Some(self.collect_registered());
        }
        self.state
            .registered
            .as_ref()
            .is_some_and(|registered| registered.contains(&key(function)))
    }

    fn registered_site(&mut self, ancestor: &At) -> bool {
        (is_function_like(ancestor.kind()) || is_class_like(ancestor.kind()))
            && (is_registered_literal(self.types, ancestor) || self.is_registered(ancestor))
    }

    /// `isInRegistration`: whether the node is handed to a registration, or sits in a registered function.
    pub fn is_in_registration(&mut self, node: &At) -> bool {
        let Some(parent) = node.parent() else { return false };
        let called =
            parent.is(k::CALL_EXPRESSION) && parent.child("expression").is_some_and(|callee| callee.same(node));
        let start = if called { &parent } else { node };
        climbs_to_registration(self.types, start) || parent.chain().any(|ancestor| self.registered_site(&ancestor))
    }
}
