//! `@Contract` clauses that promise a result.
use super::super::super::Context;
use super::whole_array;
use crate::java::flow::cfg::unwrap;
use crate::java::types::expr::Call;
use tree_sitter::Node;

/// Whether a `@Contract` clause promises a result that is not null for this call, as NullAway's contract handler
/// forces the result to non-null: the clause names one value per parameter, counting the arguments a variable
/// arity call packs into one array, and every value it names is already known to hold.
pub fn promises_value<'t>(
    context: &Context,
    call: &Call,
    arguments: &[Node<'t>],
    mut known: impl FnMut(Node<'t>) -> bool,
) -> bool {
    let formals = call.method.parameters.len();
    let packed = call.method.varargs
        && !(arguments.len() == formals && arguments.last().is_some_and(|last| whole_array(context, call, *last)));
    call.method.contract.split(';').any(|clause| {
        let Some((given, result)) = clause.split_once("->") else {
            return false;
        };
        let given: Vec<&str> = if given.trim().is_empty() {
            Vec::new()
        } else {
            given.split(',').map(str::trim).collect()
        };
        result.trim() == "!null"
            && given.len() == formals
            && given.iter().enumerate().all(|(at, part)| match *part {
                "_" => true,
                "!null" if packed && at + 1 == formals => true,
                "!null" => arguments.get(at).is_some_and(|argument| known(*argument)),
                "true" | "false" => arguments
                    .get(at)
                    .is_some_and(|argument| holds(context, *argument, *part == "true", &mut known)),
                _ => false,
            })
    })
}

/// Whether a boolean argument is known to have this value: a compile-time constant, or a check of a value against
/// null whose answer the known non-null values settle.
fn holds<'t>(context: &Context, argument: Node<'t>, wanted: bool, known: &mut impl FnMut(Node<'t>) -> bool) -> bool {
    if let Some(value) = boolean_constant(context, argument) {
        return value == wanted;
    }
    let argument = unwrap(argument);
    let Some(operator) = argument
        .child_by_field_name("operator")
        .map(|operator| context.text(operator))
        .filter(|_| argument.kind() == "binary_expression")
    else {
        return false;
    };
    let sides = (
        argument.child_by_field_name("left"),
        argument.child_by_field_name("right"),
    );
    let target = match sides {
        (Some(left), Some(right)) if unwrap(right).kind() == "null_literal" => left,
        (Some(left), Some(right)) if unwrap(left).kind() == "null_literal" => right,
        _ => return false,
    };
    let not_null = match operator {
        "!=" => wanted,
        "==" => !wanted,
        _ => return false,
    };
    not_null && known(target)
}

pub fn boolean_constant(context: &Context, expression: Node) -> Option<bool> {
    let expression = unwrap(expression);
    match expression.kind() {
        "true" => Some(true),
        "false" => Some(false),
        "unary_expression"
            if expression
                .child_by_field_name("operator")
                .is_some_and(|operator| context.text(operator) == "!") =>
        {
            boolean_constant(context, expression.child_by_field_name("operand")?).map(|value| !value)
        }
        "identifier" | "field_access" => context
            .resolver
            .constant_string(expression)
            .and_then(|value| value.parse().ok()),
        _ => None,
    }
}
