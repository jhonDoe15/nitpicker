//! `loopPlan` (`fixes/collections/loops/`): a `let` array that a loop rebuilds on every pass becomes a `const` the
//! loop pushes onto, when nothing reads the array during the loop but its length, its items and `push`.
use super::reduce::Facts;
use crate::typescript::rules::signatures::is_function;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::has_comment_in;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

const LOOPS: [&str; 5] = ["ForStatement", "ForInStatement", "ForOfStatement", "WhileStatement", "DoWhileStatement"];
const WRITE_TARGETS: [&str; 4] = ["AssignmentExpression", "UpdateExpression", "UnaryExpression", "CallExpression"];

/// One `name = name.concat(argument);` statement.
pub struct Write<'v> {
    pub statement: Node<'v>,
    pub lead: Node<'v>,
    pub argument: Node<'v>,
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
        && member.node("property").and_then(|property| property.name()).is_some_and(|name| name == "push")
        && member.parent().is_some_and(|call| call.is("CallExpression") && call.node("callee") == Some(member))
}

fn is_safe_member_read(identifier: Node) -> bool {
    let Some(member) = identifier.parent().filter(|member| member.is("MemberExpression") && member.node("object") == Some(identifier)) else {
        return false;
    };
    let computed = member.flag("computed");
    let is_length = !computed && member.node("property").and_then(|property| property.name()).is_some_and(|name| name == "length");
    let writes = member.parent().is_some_and(|user| {
        WRITE_TARGETS.contains(&user.kind())
            && (!user.is("AssignmentExpression") || user.node("left") == Some(member))
            && (!user.is("CallExpression") || user.node("callee") == Some(member))
    });
    ((is_length || computed) && !writes) || is_push_call(member)
}

fn outer_loop<'v>(statement: Node<'v>, declaration: Node) -> Option<Node<'v>> {
    statement.ancestors().filter(|ancestor| LOOPS.contains(&ancestor.kind()) && !ancestor.contains(declaration)).last()
}

fn concat_write<'v>(facts: &Facts<'_, '_, 'v>, symbol: SymbolId, identifier: Node<'v>) -> Option<Write<'v>> {
    let assignment = identifier.parent().filter(|assignment| {
        assignment.is("AssignmentExpression")
            && assignment.text("operator").as_deref() == Some("=")
            && assignment.node("left") == Some(identifier)
    })?;
    let statement = assignment.parent().filter(|statement| statement.is("ExpressionStatement"))?;
    let call = assignment.node("right").filter(|call| call.is("CallExpression"))?;
    let arguments = call.list("arguments");
    let [Some(argument)] = arguments.as_slice() else { return None };
    if call.flag("optional") || call.node("typeArguments").is_some() || argument.is("SpreadElement") {
        return None;
    }
    let callee = call.node("callee")?;
    let concat = callee.is("MemberExpression")
        && !callee.flag("computed")
        && !callee.flag("optional")
        && callee.node("property").is_some_and(|property| property.is("Identifier") && property.name().is_some_and(|name| name == "concat"));
    let lead = callee.node("object").filter(|object| concat && object.is("Identifier"))?;
    (facts.scopes.variable_named(lead) == Some(symbol)).then_some(Write { statement, lead, argument: *argument })
}

impl<'s> Facts<'_, '_, 's> {
    fn declaration(&self, symbol: SymbolId) -> Option<(Node<'s>, Node<'s>)> {
        let definitions = self.scopes.defs(symbol);
        let [definition] = definitions.as_slice() else { return None };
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

    /// The writes and the reads of the accumulator, `None` when a write is not a plain `concat` statement or a
    /// function reads it.
    fn accumulation(&self, symbol: SymbolId, declaration: Node<'s>, home: Option<Node<'s>>) -> Option<Accumulation<'s>> {
        let mut writes = Vec::new();
        let mut reads = Vec::new();
        let name = declaration.list("declarations").first().copied().flatten().and_then(|declarator| declarator.node("id"));
        for reference in self.scopes.references(symbol) {
            if Some(reference.identifier) == name {
                continue;
            }
            if reference.write {
                writes.push(concat_write(self, symbol, reference.identifier)?);
            } else if variable_scope(reference.identifier) == home {
                reads.push(reference.identifier);
            } else {
                return None;
            }
        }
        let loops: Vec<Node> = writes.iter().filter_map(|write| outer_loop(write.statement, declaration)).collect();
        if writes.is_empty() || loops.len() != writes.len() {
            return None;
        }
        reads.retain(|read| !writes.iter().any(|write| write.lead == *read));
        Some((writes, reads, loops))
    }

    /// The edits of `loopPlan`, each write rewritten by `statement_of`.
    pub fn loop_plan(&self, symbol: SymbolId, statement_of: impl Fn(&Write<'s>, &str) -> Option<String>) -> Option<Vec<Edit>> {
        let (declaration, id) = self.declaration(symbol)?;
        let home = variable_scope(declaration);
        let (writes, reads, loops) = self.accumulation(symbol, declaration, home)?;
        let loops_end = loops.iter().map(Node::end).max().unwrap_or(0);
        let exported = reads.iter().any(|read| read.parent().is_some_and(|parent| parent.is("ExportSpecifier")));
        let safe = !exported && reads.iter().all(|read| {
            if loops.iter().any(|found| found.contains(*read)) { is_safe_member_read(*read) } else { read.start() >= loops_end }
        });
        if !safe
            || !super::proofs::has_property(self.types, id, "push")
            || writes.iter().any(|write| variable_scope(write.statement) != home)
            || has_comment_in(self.context, declaration.start(), declaration.end())
        {
            return None;
        }
        let name = id.name()?;
        let mut edits = vec![Edit::replace(declaration.start(), declaration.start() + 3, "const")];
        for write in &writes {
            let text = statement_of(write, &name)?;
            if has_comment_in(self.context, write.statement.start(), write.statement.end()) {
                return None;
            }
            edits.push(Edit::replace(write.statement.start(), write.statement.end(), text));
        }
        Some(edits)
    }
}
