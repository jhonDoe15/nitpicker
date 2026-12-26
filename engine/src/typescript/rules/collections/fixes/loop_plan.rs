//! `loopPlan` (`fixes/collections/loops/`): a `let` array that a loop rebuilds on every pass becomes a `const` the
//! loop pushes onto, when nothing reads the array during the loop but its length, its items and `push`.
use super::proofs::has_property;
use super::reduce::Facts;
use crate::typescript::rules::Context;
use crate::typescript::rules::signatures::is_function;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::has_comment_in;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use oxc_semantic::SymbolId;
use std::cell::RefCell;

const LOOPS: [&str; 5] = [
    "ForStatement",
    "ForInStatement",
    "ForOfStatement",
    "WhileStatement",
    "DoWhileStatement",
];
const WRITE_TARGETS: [&str; 4] = [
    "AssignmentExpression",
    "UpdateExpression",
    "UnaryExpression",
    "CallExpression",
];

/// One statement that rebuilds the array: `name = name.concat(argument);` or `name = [...name, a, b];`, with what
/// it appends (`tail`).
pub struct Write<'v> {
    pub statement: Node<'v>,
    pub lead: Node<'v>,
    pub tail: Vec<Node<'v>>,
}

/// The writes, the reads other than the writes' own `concat` receivers, and the outermost loop of each write.
type Accumulation<'v> = (Vec<Write<'v>>, Vec<Node<'v>>, Vec<Node<'v>>);

/// `variableScope`: the function, class field, static block or program a node runs in.
fn variable_scope(node: Node) -> Option<Node> {
    let mut child = node;
    for parent in node.ancestors() {
        let field_value = parent.is("PropertyDefinition") && parent.node("value") == Some(child);
        if is_function(parent) || parent.is("StaticBlock") || field_value || parent.is("Program") {
            return Some(parent);
        }
        child = parent;
    }
    None
}

fn is_push_call(member: Node) -> bool {
    !member.flag("computed")
        && member
            .node("property")
            .and_then(|property| property.name())
            .is_some_and(|name| name == "push")
        && member
            .parent()
            .is_some_and(|call| call.is("CallExpression") && call.node("callee") == Some(member))
}

fn is_safe_member_read(identifier: Node) -> bool {
    let Some(member) = identifier
        .parent()
        .filter(|member| member.is("MemberExpression") && member.node("object") == Some(identifier))
    else {
        return false;
    };
    let computed = member.flag("computed");
    let is_length = !computed
        && member
            .node("property")
            .and_then(|property| property.name())
            .is_some_and(|name| name == "length");
    let writes = member.parent().is_some_and(|user| {
        WRITE_TARGETS.contains(&user.kind())
            && (!user.is("AssignmentExpression") || user.node("left") == Some(member))
            && (!user.is("CallExpression") || user.node("callee") == Some(member))
    });
    ((is_length || computed) && !writes) || is_push_call(member)
}

fn outer_loop<'v>(statement: Node<'v>, declaration: Node) -> Option<Node<'v>> {
    statement
        .ancestors()
        .filter(|ancestor| LOOPS.contains(&ancestor.kind()) && !ancestor.contains(declaration))
        .last()
}

/// `plainAssignmentStatement`: the `name = value` that is a statement of its own, and that statement.
fn plain_assignment(identifier: Node) -> Option<(Node, Node)> {
    let assignment = identifier.parent().filter(|assignment| {
        assignment.is("AssignmentExpression")
            && assignment.text("operator").as_deref() == Some("=")
            && assignment.node("left") == Some(identifier)
    })?;
    let statement = assignment
        .parent()
        .filter(|statement| statement.is("ExpressionStatement"))?;
    Some((assignment, statement))
}

fn concat_write<'v>(scopes: &Scopes<'_, 'v>, symbol: SymbolId, identifier: Node<'v>) -> Option<Write<'v>> {
    let (assignment, statement) = plain_assignment(identifier)?;
    let call = assignment.node("right").filter(|call| call.is("CallExpression"))?;
    let arguments = call.list("arguments");
    let [Some(argument)] = arguments.as_slice() else {
        return None;
    };
    if call.flag("optional") || call.node("typeArguments").is_some() || argument.is("SpreadElement") {
        return None;
    }
    let callee = call.node("callee")?;
    let concat = callee.is("MemberExpression")
        && !callee.flag("computed")
        && !callee.flag("optional")
        && callee
            .node("property")
            .is_some_and(|property| property.is("Identifier") && property.name().is_some_and(|name| name == "concat"));
    let lead = callee
        .node("object")
        .filter(|object| concat && object.is("Identifier"))?;
    (scopes.variable_named(lead) == Some(symbol)).then_some(Write {
        statement,
        lead,
        tail: vec![*argument],
    })
}

/// `spreadWrite`: `name = [...name, a, b];`, with no holes after the spread.
pub fn spread_write<'v>(scopes: &Scopes<'_, 'v>, symbol: SymbolId, identifier: Node<'v>) -> Option<Write<'v>> {
    let (assignment, statement) = plain_assignment(identifier)?;
    let array = assignment.node("right").filter(|array| array.is("ArrayExpression"))?;
    let elements = array.list("elements");
    let (first, rest) = elements.split_first()?;
    let lead = first
        .filter(|lead| lead.is("SpreadElement"))
        .and_then(|lead| lead.node("argument"))
        .filter(|lead| lead.is("Identifier"))?;
    let tail: Vec<Node> = rest.iter().flatten().copied().collect();
    let own = scopes
        .references(symbol)
        .iter()
        .any(|reference| reference.identifier == lead);
    (own && tail.len() == rest.len() && !tail.is_empty()).then_some(Write { statement, lead, tail })
}

/// How a rewrite reads the accumulator's writes and whether the array may be pushed onto.
pub struct Rewrite<'r, 'v> {
    pub parse: &'r dyn Fn(&Scopes<'_, 'v>, SymbolId, Node<'v>) -> Option<Write<'v>>,
    pub pushable: &'r dyn Fn(Node<'v>) -> bool,
}

fn declaration<'s>(scopes: &Scopes<'_, 's>, symbol: SymbolId) -> Option<(Node<'s>, Node<'s>)> {
    let definitions = scopes.defs(symbol);
    let [definition] = definitions.as_slice() else {
        return None;
    };
    let declarator = definition.node;
    let declaration = declarator.parent()?;
    let id = declarator.node("id")?;
    let init = declarator.node("init").filter(|init| init.is("ArrayExpression"))?;
    let holder = declaration.parent()?;
    let plain = definition.kind == DefKind::Variable
        && declaration.text("kind").as_deref() == Some("let")
        && !declaration.flag("declare")
        && declaration.list("declarations").len() == 1
        && (holder.is("BlockStatement") || holder.is("Program"))
        && id.is("Identifier")
        && !declarator.flag("definite")
        && init.list("elements").iter().all(Option::is_some);
    plain.then_some((declaration, id))
}

/// The writes and the reads of the accumulator, `None` when a write is not one `parse` reads or a function reads it.
fn accumulation<'s>(
    scopes: &Scopes<'_, 's>,
    symbol: SymbolId,
    (declaration, home): (Node<'s>, Option<Node<'s>>),
    rewrite: &Rewrite<'_, 's>,
) -> Option<Accumulation<'s>> {
    let mut writes = Vec::new();
    let mut reads = Vec::new();
    let name = declaration
        .list("declarations")
        .first()
        .copied()
        .flatten()
        .and_then(|declarator| declarator.node("id"));
    for reference in scopes.references(symbol) {
        if Some(reference.identifier) == name {
            continue;
        }
        if reference.write {
            writes.push((rewrite.parse)(scopes, symbol, reference.identifier)?);
        } else if variable_scope(reference.identifier) == home {
            reads.push(reference.identifier);
        } else {
            return None;
        }
    }
    let loops: Vec<Node> = writes
        .iter()
        .filter_map(|write| outer_loop(write.statement, declaration))
        .collect();
    if writes.is_empty() || loops.len() != writes.len() {
        return None;
    }
    reads.retain(|read| !writes.iter().any(|write| write.lead == *read));
    Some((writes, reads, loops))
}

/// The edits of `loopPlan`, each write rewritten by `statement_of`.
pub fn loop_plan<'s>(
    (context, scopes): (&Context, &Scopes<'_, 's>),
    symbol: SymbolId,
    rewrite: &Rewrite<'_, 's>,
    statement_of: impl Fn(&Write<'s>, &str) -> Option<String>,
) -> Option<Vec<Edit>> {
    let (declaration, id) = declaration(scopes, symbol)?;
    let home = variable_scope(declaration);
    let (writes, reads, loops) = accumulation(scopes, symbol, (declaration, home), rewrite)?;
    let loops_end = loops.iter().map(Node::end).max().unwrap_or(0);
    let exported = reads
        .iter()
        .any(|read| read.parent().is_some_and(|parent| parent.is("ExportSpecifier")));
    let safe = !exported
        && reads.iter().all(|read| {
            if loops.iter().any(|found| found.contains(*read)) {
                is_safe_member_read(*read)
            } else {
                read.start() >= loops_end
            }
        });
    if !safe
        || writes.iter().any(|write| variable_scope(write.statement) != home)
        || has_comment_in(context, declaration.start(), declaration.end())
        || writes
            .iter()
            .any(|write| has_comment_in(context, write.statement.start(), write.statement.end()))
        || !(rewrite.pushable)(id)
    {
        return None;
    }
    let name = id.name()?;
    let mut edits = vec![Edit::replace(declaration.start(), declaration.start() + 3, "const")];
    for write in &writes {
        let text = statement_of(write, &name)?;
        edits.push(Edit::replace(write.statement.start(), write.statement.end(), text));
    }
    Some(edits)
}

/// Whether the array has a `push` by its type, or no written type where no types are known.
pub fn is_pushable(types: Option<&RefCell<Types>>, id: Node) -> bool {
    match types.filter(|types| types.borrow_mut().asks_types()) {
        Some(types) => has_property(types, id, "push"),
        None => id.node("typeAnnotation").is_none(),
    }
}

impl<'s> Facts<'_, '_, 's> {
    /// `loopPlan` over `concat` writes.
    pub fn loop_plan(
        &self,
        symbol: SymbolId,
        statement_of: impl Fn(&Write<'s>, &str) -> Option<String>,
    ) -> Option<Vec<Edit>> {
        let rewrite = Rewrite {
            parse: &concat_write,
            pushable: &|id| is_pushable(Some(self.types), id),
        };
        loop_plan((self.context, self.scopes), symbol, &rewrite, statement_of)
    }
}
