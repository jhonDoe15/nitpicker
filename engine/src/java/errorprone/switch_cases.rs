//! What `StatementSwitchToExpressionSwitch` and `RefactorSwitch` both read from the cases of a switch: the statements of
//! a case as Error Prone's `getStatements` lists them, the labels, and whether the labels name every constant of an
//! enum.
use super::Context;
use super::reach::{case_statements, is_rule, rule_body};
use crate::engine::source::{children, named_children};
use crate::java::types::model::{Type, flag};
use tree_sitter::Node;

fn is_comment(node: Node) -> bool {
    matches!(node.kind(), "line_comment" | "block_comment")
}

/// The statements of a block, an empty statement included.
fn block_statements(block: Node) -> Vec<Node> {
    children(block)
        .into_iter()
        .filter(|part| (part.is_named() && !is_comment(*part)) || part.kind() == ";")
        .collect()
}

/// `getStatements` of a case: of a rule, its body with every block holding only one statement unwrapped; of a case
/// with a colon, its statements, a lone block case giving the statements inside it.
pub(super) fn statements_of(case: Node) -> Vec<Node> {
    if is_rule(case) {
        let Some(mut at) = rule_body(case) else {
            return Vec::new();
        };
        while at.kind() == "block" {
            match block_statements(at).as_slice() {
                [only] => at = *only,
                all => return all.to_vec(),
            }
        }
        return vec![at];
    }
    let statements = case_statements(case);
    match statements.as_slice() {
        [only] if only.kind() == "block" => block_statements(*only),
        _ => statements,
    }
}

pub(super) fn labels(case: Node) -> Vec<Node> {
    children(case)
        .into_iter()
        .filter(|part| part.kind() == "switch_label")
        .collect()
}

/// The names that the case labels spell: `ASTHelpers.getSymbol` of each label expression.
pub(super) fn label_names<'t>(context: &'t Context, all: &[Node]) -> Vec<&'t str> {
    let mut names = Vec::new();
    for label in all.iter().flat_map(|case| labels(*case)) {
        for part in named_children(label) {
            if matches!(part.kind(), "identifier" | "field_access") {
                let text = context.text(part);
                names.push(text.rsplit('.').next().unwrap_or(text).trim());
            }
        }
    }
    names
}

pub(super) enum Removable {
    Yes,
    No,
    /// The selector is not a type whose constants the engine can list.
    Unknown,
}

/// `isSwitchExhaustiveWithoutDefault`, and `isSwitchCoveringAllEnumValues`: the selector is an enum whose constants all
/// have a label.
pub(super) fn default_removable(context: &Context, selector: Node, names: &[&str]) -> Removable {
    match context.resolver.type_of(selector) {
        Some(Type::Primitive(_) | Type::Array(_)) => Removable::No,
        Some(Type::Class(name, _)) => {
            let Some(info) = context.resolver.index.get(&name) else {
                return Removable::Unknown;
            };
            let Some(count) = info.enum_constants else {
                return Removable::No;
            };
            let constants: Vec<&str> = info
                .fields
                .iter()
                .filter(|field| field.flags & flag::ENUM != 0)
                .map(|field| field.name.as_str())
                .collect();
            if constants.len() != count as usize {
                return Removable::Unknown;
            }
            if constants.iter().all(|constant| names.contains(constant)) {
                Removable::Yes
            } else {
                Removable::No
            }
        }
        _ => Removable::Unknown,
    }
}
