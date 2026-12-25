//! `isReadOnlyResult` and `isStoredResult`: what the loop does with the row or rows a query returned, which
//! decides whether a shared row from a map can stand in for it.
use super::invariants::MUTATING_METHODS;
use crate::typescript::rules::io_loops::batch::Ask;
use crate::typescript::rules::signatures::is_function;
use crate::typescript::rules::support::view::Node;
use crate::typescript::types::tables::type_flags as f;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResultKind {
    Row,
    List,
}

const DELETE: &str = "delete";
const LIST_READS: [&str; 15] = [
    "map",
    "filter",
    "forEach",
    "some",
    "every",
    "find",
    "findIndex",
    "includes",
    "indexOf",
    "slice",
    "join",
    "reduce",
    "flatMap",
    "at",
    "concat",
];
const ESCAPES: [&str; 14] = [
    "push",
    "add",
    "set",
    "log",
    "info",
    "warn",
    "error",
    "debug",
    "stringify",
    "String",
    "Boolean",
    "keys",
    "values",
    "entries",
];
const STORING: [&str; 3] = ["push", "add", "set"];
const PRIMITIVE_FLAGS: u32 = f::STRING_LIKE
    | f::NUMBER_LIKE
    | f::BOOLEAN_LIKE
    | f::BIG_INT_LIKE
    | f::ENUM_LIKE
    | f::NULL
    | f::UNDEFINED
    | f::VOID;
const READ_OPERATORS: [&str; 3] = ["!", "typeof", "void"];

#[derive(Clone, Copy)]
struct Chain<'v> {
    top: Node<'v>,
    parent: Node<'v>,
}

fn property_name(member: Node) -> String {
    let property = member
        .node("property")
        .filter(|property| !member.flag("computed") && property.is("Identifier"));
    property
        .and_then(|property| property.name())
        .map_or_else(|| "[]".to_string(), |name| name.into_owned())
}

fn climb(identifier: Node) -> Option<(Chain, Vec<String>)> {
    let mut names = Vec::new();
    let mut top = identifier;
    for parent in identifier.ancestors() {
        if parent.is("MemberExpression") && parent.node("object") == Some(top) {
            names.push(property_name(parent));
        } else if !matches!(
            parent.kind(),
            "TSNonNullExpression" | "ChainExpression" | "TSAsExpression"
        ) {
            return Some((Chain { top, parent }, names));
        }
        top = parent;
    }
    None
}

fn last_name(callee: Option<Node>) -> String {
    match callee {
        Some(callee) if callee.is("MemberExpression") => property_name(callee),
        Some(callee) if callee.is("Identifier") => callee.name().map(|name| name.into_owned()).unwrap_or_default(),
        _ => String::new(),
    }
}

fn is_write(Chain { top, parent }: Chain) -> bool {
    match parent.kind() {
        "AssignmentExpression" => parent.node("left") == Some(top),
        "UpdateExpression" => true,
        "UnaryExpression" => parent.text("operator").as_deref() == Some(DELETE),
        "ForOfStatement" | "ForInStatement" => parent.node("left") == Some(top),
        _ => false,
    }
}

fn settled(chain: Chain) -> Chain {
    let Chain { mut top, mut parent } = chain;
    for ancestor in chain.parent.ancestors() {
        if !parent.is("LogicalExpression") {
            break;
        }
        top = parent;
        parent = ancestor;
    }
    Chain { top, parent }
}

fn is_safe_flow(start: Chain) -> bool {
    let Chain { top, parent } = settled(start);
    match parent.kind() {
        "CallExpression" => {
            parent.node("callee") != Some(top) && ESCAPES.contains(&last_name(parent.node("callee")).as_str())
        }
        "UnaryExpression" => parent
            .text("operator")
            .is_some_and(|operator| READ_OPERATORS.contains(&operator.as_ref())),
        "IfStatement" | "ConditionalExpression" => parent.node("test") == Some(top),
        kind => matches!(
            kind,
            "ReturnStatement" | "TemplateLiteral" | "BinaryExpression" | "SpreadElement"
        ),
    }
}

fn is_writing_node(node: Node) -> bool {
    match node.kind() {
        "AssignmentExpression" | "UpdateExpression" => true,
        "UnaryExpression" => node.text("operator").as_deref() == Some(DELETE),
        "CallExpression" => node.node("callee").is_some_and(|callee| {
            callee.is("MemberExpression") && MUTATING_METHODS.contains(&property_name(callee).as_str())
        }),
        _ => false,
    }
}

fn is_plain_argument(argument: Node) -> bool {
    if argument.is("Literal") {
        return true;
    }
    let function = argument.is("ArrowFunctionExpression") || argument.is("FunctionExpression");
    function && !argument.descendants().into_iter().any(is_writing_node)
}

fn is_call_read(names: &[String], kind: ResultKind) -> bool {
    let method = names.last().map(String::as_str).unwrap_or_default();
    match names.len() {
        0 => false,
        1 => kind == ResultKind::List && LIST_READS.contains(&method),
        _ => !MUTATING_METHODS.contains(&method),
    }
}

fn is_condition(Chain { top, parent }: Chain) -> bool {
    ((parent.is("IfStatement") || parent.is("ConditionalExpression")) && parent.node("test") == Some(top))
        || parent.is("LogicalExpression")
        || parent.is("BinaryExpression")
}

/// The node of the variable scope a node is in: its function, class field initializer or static block.
fn variable_scope(node: Node) -> Option<Node> {
    node.ancestors()
        .find(|ancestor| is_function(*ancestor) || ancestor.is("StaticBlock") || ancestor.is("PropertyDefinition"))
}

impl<'v> Ask<'_, '_, 'v> {
    fn is_primitive(&self, node: Node) -> bool {
        self.types.borrow_mut().has_only_type_flags(node, PRIMITIVE_FLAGS)
    }

    fn is_allowed_use(&self, identifier: Node, kind: ResultKind) -> bool {
        let Some((chain, names)) = climb(identifier).filter(|(chain, _)| !is_write(*chain)) else {
            return false;
        };
        let Chain { top, parent } = chain;
        if parent.is("CallExpression") && parent.node("callee") == Some(top) {
            return is_call_read(&names, kind) && parent.nodes("arguments").into_iter().all(is_plain_argument);
        }
        (!names.is_empty() && self.is_primitive(top))
            || is_safe_flow(chain)
            || (!names.is_empty() && is_condition(chain))
    }

    fn result_references(&self, declarator: Node<'v>) -> Option<Vec<Node<'v>>> {
        let id = declarator.node("id").filter(|id| id.is("Identifier"))?;
        let variable = self.scopes.variable_named(id)?;
        Some(
            self.scopes
                .references(variable)
                .into_iter()
                .map(|reference| reference.identifier)
                .filter(|identifier| *identifier != id)
                .collect(),
        )
    }

    /// `isReadOnlyResult`.
    pub fn is_read_only_result(&self, declarator: Node<'v>, kind: ResultKind) -> bool {
        let Some(references) = self.result_references(declarator) else {
            return false;
        };
        let declared = variable_scope(declarator);
        references.into_iter().all(|identifier| {
            identifier.is("Identifier")
                && variable_scope(identifier) == declared
                && self.is_allowed_use(identifier, kind)
        })
    }

    fn is_stored(&self, identifier: Node) -> bool {
        let Some((Chain { top, parent }, _)) = climb(identifier) else {
            return false;
        };
        parent.is("CallExpression")
            && parent.node("callee") != Some(top)
            && STORING.contains(&last_name(parent.node("callee")).as_str())
            && !self.is_primitive(top)
    }

    /// `isStoredResult`.
    pub fn is_stored_result(&self, declarator: Node<'v>) -> bool {
        self.result_references(declarator)
            .unwrap_or_default()
            .into_iter()
            .any(|identifier| identifier.is("Identifier") && self.is_stored(identifier))
    }
}
