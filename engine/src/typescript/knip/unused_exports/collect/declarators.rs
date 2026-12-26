//! `handleVariableDeclarator` of `typescript/visitors/imports.ts`: what a declaration takes from `import()` and
//! `require()`, the aliases it gives to imports, and the members it destructures from them.
use super::members::Path;
use super::{Collector, DEFAULT, How, Local, STAR, string_value};
use crate::typescript::knip::unused_exports::imports::{Phase, Site};
use oxc_ast::ast::{
    Argument, ArrayExpression, ArrayPattern, BindingPattern, BindingProperty, CallExpression, Expression,
    ImportExpression, ObjectExpression, ObjectPattern, ObjectPropertyKind, PropertyKey, VariableDeclarator,
};
use oxc_span::GetSpan;

impl Collector<'_> {
    pub(super) fn declarator(&mut self, declarator: &VariableDeclarator) {
        let Some(init) = &declarator.init else { return };
        let (awaited, value) = match init {
            Expression::AwaitExpression(waited) => (true, &waited.argument),
            other => (false, other),
        };
        if let Expression::ImportExpression(import) = value
            && let Some(specifier) = string_value(&import.source)
        {
            return self.imported(&declarator.id, import, &specifier, awaited);
        }
        if let Some((specifier, at)) = required(init) {
            return self.required(&declarator.id, &specifier, at);
        }
        if awaited
            && let BindingPattern::ArrayPattern(bindings) = &declarator.id
            && let Some(imports) = promise_all(value)
        {
            self.imported_together(bindings, imports);
        }
        match &declarator.id {
            BindingPattern::BindingIdentifier(id) => self.aliased(id.name.as_str(), init),
            BindingPattern::ObjectPattern(pattern) => self.destructured_import(pattern, init),
            _ => {}
        }
    }

    /// `const x = await import('./y')`, `const { a } = await import('./y')` and the same without `await`.
    fn imported(&mut self, binding: &BindingPattern, import: &ImportExpression, specifier: &str, awaited: bool) {
        self.handled_imports.insert(import.span.start);
        let site = Site::new(import.source.span().start, false, Phase::Walk);
        match binding {
            BindingPattern::ObjectPattern(pattern) => self.bind_members(specifier, pattern),
            BindingPattern::BindingIdentifier(id) if awaited => {
                let name = id.name.as_str();
                self.add_import(specifier, Some(DEFAULT), Some(name), None, How::Plain, site);
                if let Some(target) = self.target(specifier) {
                    let local = Local {
                        imported: STAR.to_string(),
                        target,
                        namespace: true,
                        dynamic: true,
                    };
                    self.locals.insert(name.to_string(), local);
                }
            }
            _ => self.add_import(specifier, None, None, None, How::Opaque, site),
        }
    }

    fn required(&mut self, binding: &BindingPattern, specifier: &str, at: u32) {
        let site = Site::new(at, false, Phase::Walk);
        match binding {
            BindingPattern::ObjectPattern(pattern) => self.bind_members(specifier, pattern),
            BindingPattern::BindingIdentifier(id) => {
                self.add_import(specifier, Some(DEFAULT), Some(id.name.as_str()), None, How::Plain, site);
            }
            _ => self.add_import(specifier, None, None, None, How::Plain, site),
        }
    }

    /// Each property of `{ a, b: c, ...rest }` as an import of its own.
    fn bind_members(&mut self, specifier: &str, pattern: &ObjectPattern) {
        for property in &pattern.properties {
            let imported = member_name(property);
            let local = match &property.value {
                BindingPattern::BindingIdentifier(id) => Some(id.name.to_string()),
                _ => imported.clone(),
            };
            let alias = local.filter(|local| Some(local) != imported.as_ref());
            let site = Site::new(property.key.span().start, false, Phase::Walk);
            self.add_import(specifier, imported.as_deref(), alias.as_deref(), None, How::Plain, site);
        }
        if let Some(rest) = &pattern.rest
            && let BindingPattern::BindingIdentifier(id) = &rest.argument
        {
            let site = Site::new(rest.span.start, false, Phase::Walk);
            self.add_import(specifier, Some(STAR), Some(id.name.as_str()), None, How::Plain, site);
        }
    }

    /// `const [a, { b }] = await Promise.all([import('./a'), import('./b')])`.
    fn imported_together(&mut self, bindings: &ArrayPattern, imports: &ArrayExpression) {
        for (index, element) in imports.elements.iter().enumerate() {
            let Some(Expression::ImportExpression(import)) = element.as_expression() else {
                continue;
            };
            let Some(specifier) = string_value(&import.source) else {
                continue;
            };
            self.handled_imports.insert(import.span.start);
            let site = Site::new(import.source.span().start, false, Phase::Walk);
            match bindings.elements.get(index).and_then(Option::as_ref) {
                Some(BindingPattern::ObjectPattern(pattern)) => {
                    for property in &pattern.properties {
                        let site = Site::new(property.key.span().start, false, Phase::Walk);
                        self.add_import(
                            &specifier,
                            member_name(property).as_deref(),
                            None,
                            None,
                            How::Plain,
                            site,
                        );
                    }
                }
                Some(BindingPattern::BindingIdentifier(id)) => {
                    self.add_import(
                        &specifier,
                        Some(DEFAULT),
                        Some(id.name.as_str()),
                        None,
                        How::Plain,
                        site,
                    );
                }
                _ => self.add_import(&specifier, None, None, None, How::Plain, site),
            }
        }
    }

    /// `const alias = imported`, `const alias = test ? imported : other` and
    /// `const alias = { ...imported, key: namespace }`.
    fn aliased(&mut self, alias: &str, init: &Expression) {
        match init {
            Expression::Identifier(_) => self.add_alias(alias, init),
            Expression::ConditionalExpression(choice) => {
                self.add_alias(alias, &choice.consequent);
                self.add_alias(alias, &choice.alternate);
            }
            Expression::ObjectExpression(object) => {
                for property in &object.properties {
                    match property {
                        ObjectPropertyKind::SpreadProperty(spread) => self.add_alias(alias, &spread.argument),
                        ObjectPropertyKind::ObjectProperty(it) => {
                            if let (PropertyKey::StaticIdentifier(key), Expression::Identifier(value)) =
                                (&it.key, &it.value)
                                && self.is_namespace(value.name.as_str())
                            {
                                let name = value.name.to_string();
                                self.add_ref(&name, name.clone());
                                self.containers
                                    .entry(alias.to_string())
                                    .or_default()
                                    .insert(key.name.to_string(), name);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn add_alias(&mut self, alias: &str, value: &Expression) {
        let Expression::Identifier(value) = value else { return };
        let name = value.name.to_string();
        let Some(local) = self.locals.get(&name) else { return };
        let (target, namespace) = (local.target.clone(), local.namespace);
        self.aliases
            .entry(alias.to_string())
            .or_default()
            .push((name.clone(), target));
        if namespace {
            self.add_ref(&name, name.clone());
        }
    }

    /// `const { a } = imported` and `const { a } = imported.b.c` use the members `a`; the defaults of the pattern use
    /// imported names.
    fn destructured_import(&mut self, pattern: &ObjectPattern, init: &Expression) {
        if let Some(Path { root: name, parts, .. }) = Path::of(init)
            && let Some(found) = self.locals.get(&name)
        {
            let (namespace, dynamic) = (found.namespace, found.dynamic);
            let first = if namespace {
                name.clone()
            } else {
                found.imported.clone()
            };
            let prefix = std::iter::once(first)
                .chain(parts.iter().cloned())
                .collect::<Vec<_>>()
                .join(".");
            for property in &pattern.properties {
                let Some(key) = identifier_key(&property.key) else {
                    continue;
                };
                match dynamic {
                    true if parts.is_empty() => self.add_used(&name, &key),
                    true => {}
                    false => self.add_ref(&name, format!("{prefix}.{key}")),
                }
            }
            if namespace && parts.is_empty() && pattern.rest.is_some() {
                self.add_opaque(&name);
            }
        }
        for property in &pattern.properties {
            let BindingPattern::AssignmentPattern(assigned) = &property.value else {
                continue;
            };
            let Expression::Identifier(default) = &assigned.right else {
                continue;
            };
            let name = default.name.to_string();
            let Some(target) = self.locals.get(&name).map(|local| local.target.clone()) else {
                continue;
            };
            if self.is_namespace(&name) {
                self.add_opaque(&name);
            } else {
                self.add_ref(&name, name.clone());
            }
            if let BindingPattern::BindingIdentifier(left) = &assigned.left {
                self.aliases
                    .entry(left.name.to_string())
                    .or_default()
                    .push((name, target));
            }
        }
    }
}

/// `require('./x')` with exactly one argument: the module and where its name is written.
pub(super) fn required(expression: &Expression) -> Option<(String, u32)> {
    let Expression::CallExpression(call) = expression else {
        return None;
    };
    required_by(call)
}

pub(super) fn required_by(call: &CallExpression) -> Option<(String, u32)> {
    let Expression::Identifier(callee) = &call.callee else {
        return None;
    };
    let [argument] = call.arguments.as_slice() else {
        return None;
    };
    if callee.name != "require" {
        return None;
    }
    let specifier = string_value(argument.as_expression()?)?;
    Some((specifier, argument.span().start))
}

/// The list in `Promise.all([...])`.
fn promise_all<'b, 'a>(value: &'b Expression<'a>) -> Option<&'b ArrayExpression<'a>> {
    let Expression::CallExpression(call) = value else {
        return None;
    };
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return None;
    };
    let is_promise = matches!(&member.object, Expression::Identifier(object) if object.name == "Promise");
    match call.arguments.first() {
        Some(Argument::ArrayExpression(list)) if is_promise && member.property.name == "all" => Some(list),
        _ => None,
    }
}

/// The name of a key knip's tree holds as an `Identifier`, which `[key]` is too.
pub(super) fn identifier_key(key: &PropertyKey) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(key) => Some(key.name.to_string()),
        PropertyKey::Identifier(key) => Some(key.name.to_string()),
        _ => None,
    }
}

fn member_name(property: &BindingProperty) -> Option<String> {
    match &property.key {
        PropertyKey::StringLiteral(key) => key.value.as_str().map(String::from),
        key => identifier_key(key),
    }
}

/// `findSpreads` of `handleExportNamed`: the imports `export const name = { ...imported, a: { ...other } }` spreads,
/// each with the path it lands at.
pub(super) fn spread_names(object: &ObjectExpression, path: &str, found: &mut Vec<(String, String)>) {
    for property in &object.properties {
        match property {
            ObjectPropertyKind::SpreadProperty(spread) => {
                if let Expression::Identifier(name) = &spread.argument {
                    found.push((name.name.to_string(), path.to_string()));
                }
            }
            ObjectPropertyKind::ObjectProperty(it) => {
                if let (Expression::ObjectExpression(inner), Some(key)) = (&it.value, identifier_key(&it.key)) {
                    spread_names(inner, &format!("{path}.{key}"), found);
                }
            }
        }
    }
}
