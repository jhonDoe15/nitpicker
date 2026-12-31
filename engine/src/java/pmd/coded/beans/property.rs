//! The properties of a bean: its fields and the methods that read and write them.
use super::has_lombok;
use super::types::Types;
use crate::java::pmd::coded::checks::shown_type;
use crate::java::pmd::coded::ctx::Hit;
use crate::java::pmd::coded::hit_saying;
use crate::java::pmd::coded::naming::capitalized;
use crate::java::types::model::Type;
use std::collections::BTreeMap;

/// The members that belong to a property of a bean. The last one of a kind counts.
#[derive(Default)]
pub struct Property {
    field: Option<u32>,
    getter: Option<u32>,
    indexed_getter: Option<u32>,
    setter: Option<u32>,
    indexed_setter: Option<u32>,
}

pub struct Bean<'s, 'c, 'm, 'a, 't> {
    pub types: &'s Types<'c, 'm, 'a, 't>,
    pub class: u32,
    pub name: String,
    pub has_getters: bool,
    pub has_setters: bool,
}

fn collect_method(types: &Types, method: u32, found: &mut BTreeMap<String, Property>) {
    let name = types.ctx.text(method, "Name");
    let prefix = ["get", "set", "is"].into_iter().find(|prefix| name.starts_with(prefix));
    let Some(prefix) = prefix else { return };
    let is_indexed = || types.parameter(method, 0) == Some(Type::Primitive("int"));
    let role: fn(&mut Property) -> &mut Option<u32> = match (prefix, types.parameters(method).len()) {
        ("get" | "is", 0) => |property| &mut property.getter,
        ("get" | "is", 1) if is_indexed() => |property| &mut property.indexed_getter,
        ("set", 1) => |property| &mut property.setter,
        ("set", 2) if is_indexed() => |property| &mut property.indexed_setter,
        _ => return,
    };
    *role(found.entry(name[prefix.len()..].to_string()).or_default()) = Some(method);
}

/// The properties of a class by their names, as PMD's `collectFields` and `collectMethods` find them.
pub fn properties(types: &Types, class: u32) -> BTreeMap<String, Property> {
    let ctx = types.ctx;
    let mut found: BTreeMap<String, Property> = BTreeMap::new();
    for field in ctx.declarations(class, "FieldDeclaration") {
        if ctx.has_modifier(field, "static") || ctx.has_modifier(field, "transient") {
            continue;
        }
        for variable in ctx.declared_variables(field) {
            let name = capitalized(&ctx.text(variable, "Name"));
            found.entry(name).or_default().field = Some(variable);
        }
    }
    for method in ctx.declarations(class, "MethodDeclaration") {
        collect_method(types, method, &mut found);
    }
    found
}

fn element(kind: Option<Type>) -> Option<Type> {
    match kind {
        Some(Type::Array(element)) => Some(*element),
        other => other,
    }
}

impl Bean<'_, '_, '_, '_, '_> {
    pub fn check(&self, name: &str, property: &Property, out: &mut Vec<Hit>) {
        if let Some(variable) = property.field
            && let Some(field) = self.types.ctx.enclosing(variable, &["FieldDeclaration"])
        {
            self.check_missing((name, property), (field, variable), out);
            if let Some(getter) = property.getter {
                self.check_getter((name, getter), (field, variable), out);
            }
        }
        self.check_types(name, property, out);
    }

    fn say(&self, node: u32, what: &str) -> Hit {
        hit_saying(node, format!("The bean ''{}'' {what}", self.name))
    }

    fn check_missing(&self, (name, property): (&str, &Property), (field, variable): (u32, u32), out: &mut Vec<Hit>) {
        let ctx = self.types.ctx;
        let no_getter = !self.has_getters && property.getter.is_none() && !has_lombok(ctx, field, "Getter");
        let no_setter = !self.has_setters
            && property.setter.is_none()
            && !ctx.has_modifier(field, "final")
            && !has_lombok(ctx, field, "Setter");
        let missing = match (no_getter, no_setter) {
            (true, true) => "a getter and a setter",
            (true, false) => "a getter",
            (false, true) => "a setter",
            (false, false) => return,
        };
        out.push(self.say(variable, &format!("is missing {missing} for property ''{name}''.")));
    }

    fn check_getter(&self, (name, getter): (&str, u32), (field, variable): (u32, u32), out: &mut Vec<Hit>) {
        let ctx = self.types.ctx;
        if !ctx.is_void(getter) && self.types.variable(field, variable) != self.types.result(getter) {
            let shown = shown_type(ctx, self.class, field, variable);
            let what = format!("should return a ''{shown}'' in getter of property ''{name}''.");
            out.push(self.say(getter, &what));
        }
        let is_boolean = ctx.type_is(variable, "java.lang.Boolean") || ctx.type_is(variable, "boolean");
        if is_boolean && !ctx.text(getter, "Name").starts_with("is") {
            let what = format!("should use the method name ''is{name}'' for the getter of property ''{name}''.");
            out.push(self.say(getter, &what));
        }
    }

    fn check_types(&self, name: &str, property: &Property, out: &mut Vec<Hit>) {
        let ctx = self.types.ctx;
        let written = property.setter.map(|setter| self.types.parameter(setter, 0));
        let read = property.getter.map(|getter| self.types.result(getter));
        if let (None, Some(getter), Some(read), Some(written)) = (property.field, property.getter, &read, &written)
            && (ctx.is_void(getter) || read != written)
        {
            let what = format!("has a property ''{name}'' with getter and setter that don''t have the same type.");
            out.push(self.say(getter, &what));
        }
        if let (Some(read), Some(indexed)) = (read, property.indexed_getter)
            && element(read) != self.types.result(indexed)
        {
            let what = format!("has a property ''{name}'' with an indexed getter using the wrong type.");
            out.push(self.say(indexed, &what));
        }
        if let (Some(written), Some(indexed)) = (written, property.indexed_setter)
            && element(written) != self.types.parameter(indexed, 1)
        {
            let what = format!("has a property ''{name}'' with an indexed setter using the wrong type.");
            out.push(self.say(indexed, &what));
        }
    }
}
