//! What the library models and contracts say about a called method.
use super::super::Context;
use super::{Flow, contracts, models};
use crate::java::flow::cfg::{Guard, unwrap};
use crate::java::types::expr::Call;
use crate::java::types::model::Type;
use crate::java::types::scope::Resolver;
use tree_sitter::Node;

mod promises;

pub use promises::{boolean_constant, promises_value};

/// Whether the last argument of a variable arity call is passed as the array itself rather than as an element.
pub fn whole_array(context: &Context, call: &Call, argument: Node) -> bool {
    let dimensions = |mut kind: &Type| {
        let mut count = 0;
        while let Type::Array(element) = kind {
            count += 1;
            kind = element;
        }
        count
    };
    unwrap(argument).kind() == "null_literal"
        || match (call.method.parameters.last(), context.resolver.type_of(argument)) {
            (Some(formal), Some(given)) => dimensions(&given) >= dimensions(formal) && dimensions(formal) > 0,
            _ => false,
        }
}

fn arity(written: &str) -> usize {
    if written.is_empty() {
        0
    } else {
        written.split(',').count()
    }
}

pub fn fits(resolver: &Resolver, row: &models::Model, call: &Call, inherited: bool) -> bool {
    let same_types = || {
        row.2.split(',').zip(&call.method.parameters).all(|(written, kind)| {
            let written = written.trim();
            !written.contains('.') || written.ends_with("[]") || written.ends_with("...") || written == kind.name()
        })
    };
    let creates = call.method.name == "<init>" && row.0 == call.declaring && row.0.rsplit('.').next() == Some(row.1);
    (row.1 == call.method.name || creates)
        && arity(row.2) == call.method.parameters.len()
        && (row.2.is_empty() || same_types())
        && (row.0 == call.declaring
            || inherited && resolver.index.is_subtype(&call.declaring, row.0)
            || resolver.index.is_subtype(row.0, &call.declaring) && inherited)
}

/// The parameter positions a table names for the called method.
pub fn modelled(resolver: &Resolver, table: &[models::Model], call: &Call) -> Vec<usize> {
    table
        .iter()
        .filter(|row| fits(resolver, row, call, true))
        .map(|row| row.3)
        .collect()
}

pub fn has_model(resolver: &Resolver, table: &[models::Model], call: &Call, inherited: bool) -> bool {
    table.iter().any(|row| fits(resolver, row, call, inherited))
}

pub fn nullable_model(resolver: &Resolver, call: &Call, inherited: bool) -> bool {
    has_model(resolver, models::ALWAYS_NULLABLE_RETURNS, call, inherited)
        || has_model(
            resolver,
            models::NULLABLE_RETURNS_JSPECIFY_MODE_DISABLED,
            call,
            inherited,
        )
}

pub fn map_method(resolver: &Resolver, call: &Call, name: &str, parameters: usize) -> bool {
    call.method.name == name
        && call.method.parameters.len() == parameters
        && (call.declaring == "java.util.Map" || resolver.index.is_subtype(&call.declaring, "java.util.Map"))
}

/// What the flow graph adds after a call: Guava's `checkState` and `checkArgument` throw unless their first
/// argument holds, then each `fail` clause of the called method's contract.
pub fn guard(context: &Context, call: Node) -> Vec<Guard> {
    let Some(found) = context.resolver.resolve_call(call) else {
        return Vec::new();
    };
    let name = call.child_by_field_name("name").map(|name| context.text(name));
    let arguments = Flow::arguments(call);
    let mut guards = Vec::new();
    if matches!(name, Some("checkState" | "checkArgument"))
        && found.declaring == "com.google.common.base.Preconditions"
        && !arguments.is_empty()
    {
        guards.push(Guard::Unless(0));
    }
    let whole = || arguments.last().is_some_and(|last| whole_array(context, &found, *last));
    guards.extend(contracts::guards(&found, arguments.len(), whole));
    guards
}
