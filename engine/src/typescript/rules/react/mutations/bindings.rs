//! `mutationBinding`: how the result of a mutation hook is used in a component: which trigger calls it has and whether
//! its error or status is read.
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

#[derive(Clone, Copy, PartialEq)]
pub enum Trigger {
    Mutate,
    MutateAsync,
}

pub struct Mutation<'v> {
    pub hook: Node<'v>,
    pub triggers: Vec<(Node<'v>, Trigger)>,
    pub loose_uses: bool,
    pub failure_read: bool,
}

const READ_NAMES: &[&str] = &["error", "isError", "status", "failureReason", "isIdle"];
const HARMLESS_NAMES: &[&str] = &["isPending", "isLoading", "isSuccess", "data", "reset", "variables"];

fn trigger_named(name: Option<&str>) -> Option<Trigger> {
    match name {
        Some("mutate") => Some(Trigger::Mutate),
        Some("mutateAsync") => Some(Trigger::MutateAsync),
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct Reading {
    failure_read: bool,
    loose: bool,
}

const UNREAD: Reading = Reading {
    failure_read: false,
    loose: false,
};
const FAILURE_READ: Reading = Reading {
    failure_read: true,
    loose: false,
};

type Found<'v> = Vec<(Node<'v>, Trigger)>;

/// ESLint's `reference.init`: the write the scope manager adds for the name an initialized declarator binds.
fn is_initialization(scopes: &Scopes, symbol: SymbolId, identifier: Node) -> bool {
    scopes
        .defs(symbol)
        .iter()
        .any(|definition| definition.kind == DefKind::Variable && definition.name == identifier)
}

fn callee_references<'v>(scopes: &Scopes<'_, 'v>, symbol: SymbolId, kind: Trigger, found: &mut Found<'v>) -> bool {
    let mut loose = false;
    for reference in scopes.references_with_types(symbol) {
        let identifier = reference.identifier;
        if is_initialization(scopes, symbol, identifier) || !identifier.is("Identifier") {
            continue;
        }
        match identifier.parent() {
            Some(parent) if parent.is("CallExpression") && parent.node("callee") == Some(identifier) => {
                found.push((identifier, kind))
            }
            _ => loose = true,
        }
    }
    loose
}

fn read_property<'v>(scopes: &Scopes<'_, 'v>, property: Node<'v>, found: &mut Found<'v>) -> Reading {
    if !property.is("Property") || property.flag("computed") {
        return FAILURE_READ;
    }
    let key = property.node("key").and_then(|key| key.name());
    let value = property.node("value");
    let target = value.map(|value| {
        if value.is("AssignmentPattern") {
            value.node("left").unwrap_or(value)
        } else {
            value
        }
    });
    if key.as_deref().is_some_and(|name| READ_NAMES.contains(&name)) {
        return FAILURE_READ;
    }
    if let (Some(kind), Some(target)) = (
        trigger_named(key.as_deref()),
        target.filter(|target| target.is("Identifier")),
    ) {
        let loose = scopes
            .declared_named(target)
            .is_some_and(|symbol| callee_references(scopes, symbol, kind, found));
        return Reading {
            failure_read: false,
            loose,
        };
    }
    Reading {
        failure_read: false,
        loose: key.is_none(),
    }
}

fn read_use<'v>(scopes: &Scopes<'_, 'v>, symbol: SymbolId, identifier: Node<'v>, found: &mut Found<'v>) -> Reading {
    if is_initialization(scopes, symbol, identifier) {
        return UNREAD;
    }
    let Some(parent) = identifier.parent().filter(|parent| {
        parent.is("MemberExpression") && parent.node("object") == Some(identifier) && !parent.flag("computed")
    }) else {
        return FAILURE_READ;
    };
    let name = parent.node("property").and_then(|property| property.name());
    let kind = trigger_named(name.as_deref());
    let called = parent
        .parent()
        .is_some_and(|call| call.is("CallExpression") && call.node("callee") == Some(parent));
    match kind {
        Some(kind) if called => {
            found.push((parent, kind));
            UNREAD
        }
        Some(_) => Reading {
            failure_read: false,
            loose: true,
        },
        None => {
            let name = name.as_deref().unwrap_or("");
            Reading {
                failure_read: READ_NAMES.contains(&name) || !HARMLESS_NAMES.contains(&name),
                loose: false,
            }
        }
    }
}

pub fn mutation_binding<'v>(scopes: &Scopes<'_, 'v>, declarator: Node<'v>, hook: Node<'v>) -> Option<Mutation<'v>> {
    let id = declarator.node("id")?;
    let mut found: Found = Vec::new();
    let readings: Vec<Reading> = if id.is("ObjectPattern") {
        id.nodes("properties")
            .into_iter()
            .map(|property| read_property(scopes, property, &mut found))
            .collect()
    } else if id.is("Identifier") {
        let symbol = scopes.declared_named(id);
        symbol
            .map(|symbol| {
                scopes
                    .references_with_types(symbol)
                    .into_iter()
                    .map(|reference| read_use(scopes, symbol, reference.identifier, &mut found))
                    .collect()
            })
            .unwrap_or_default()
    } else {
        return None;
    };
    Some(Mutation {
        hook,
        triggers: found,
        loose_uses: readings.iter().any(|reading| reading.loose),
        failure_read: readings.iter().any(|reading| reading.failure_read),
    })
}
