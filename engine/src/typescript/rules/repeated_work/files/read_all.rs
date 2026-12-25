//! `no-read-all-before-pass`: every input read into memory before one pass over them. Ported from
//! `no-read-all-before-pass.mts`.
use super::filled::{push_loop_filler, read_all_init};
use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::{member_name, outer_of, some_node};
use crate::typescript::rules::repeated_work::calls::is_fs_call;
use crate::typescript::rules::repeated_work::exits::pure_work::is_fs_read;
use crate::typescript::rules::repeated_work::{is_const_declarator, plain, reads_name};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-read-all-before-pass";
const WRITES: &[&str] = &[
    "append", "copy", "cp", "move", "mv", "output", "remove", "rename", "rm", "truncate", "unlink", "write",
];
const REPEATS: &[&str] = &[
    "ForOfStatement",
    "ForInStatement",
    "ForStatement",
    "WhileStatement",
    "DoWhileStatement",
    "FunctionDeclaration",
    "FunctionExpression",
    "ArrowFunctionExpression",
];

fn single_pass(usage: Node) -> Option<Node> {
    let outer = outer_of(usage);
    let parent = outer.parent()?;
    if parent.is("ForOfStatement") && parent.node("right") == Some(outer) {
        return parent.node("body");
    }
    if !parent.is("MemberExpression") || parent.node("object") != Some(outer) {
        return None;
    }
    let call = outer_of(parent).parent().filter(|call| call.is("CallExpression"))?;
    let arguments = call.list("arguments");
    let statement = call
        .parent()
        .is_some_and(|statement| statement.is("ExpressionStatement"));
    if statement && member_name(parent).as_deref() == Some("forEach") && arguments.len() == 1 {
        arguments[0]
    } else {
        None
    }
}

fn writes_files(scopes: &Scopes, pass: Node) -> bool {
    some_node(pass, &mut |node| {
        let Some(callee) = node.node("callee").filter(|_| node.is("CallExpression")).map(plain) else {
            return false;
        };
        let name = if callee.is("Identifier") {
            callee.name().map(|name| name.into_owned())
        } else {
            member_name(callee)
        };
        let name = name.unwrap_or_default();
        WRITES.iter().any(|write| name.starts_with(write))
            || (is_fs_call(scopes, callee) && !is_fs_read(scopes, callee))
    })
}

fn repeated_again(usage: Node, declarator: Node) -> bool {
    usage.ancestors().any(|ancestor| {
        REPEATS.contains(&ancestor.kind())
            && !ancestor.contains(declarator)
            && !(ancestor.is("ForOfStatement") && ancestor.node("right").is_some_and(|right| right.contains(usage)))
    })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found = Vec::new();
    for declarator in view.nodes().filter(|node| is_const_declarator(*node)) {
        let (Some(id), Some(init)) = (
            declarator.node("id").filter(|id| id.is("Identifier")),
            declarator.node("init"),
        ) else {
            continue;
        };
        let Some(name) = id.name() else { continue };
        let declaration = declarator.parent().expect("declaration");
        let statements = declaration
            .parent()
            .map(|holder| holder.list("body"))
            .unwrap_or_default();
        let next = statements
            .iter()
            .position(|statement| *statement == Some(declaration))
            .and_then(|index| statements.get(index + 1).copied().flatten());
        let initial = plain(init);
        let filler = if initial.is("ArrayExpression") && initial.list("elements").is_empty() {
            push_loop_filler(scopes, next, &name)
        } else {
            None
        };
        if filler.is_none() && !read_all_init(scopes, init) {
            continue;
        }
        let Some(symbol) = variable_of(scopes, id) else {
            continue;
        };
        let names: Vec<Node> = scopes.defs(symbol).iter().map(|definition| definition.name).collect();
        let uses: Vec<Node> = scopes
            .references(symbol)
            .into_iter()
            .map(|reference| reference.identifier)
            .filter(|identifier| {
                !names.contains(identifier) && filler.is_none_or(|filler| !filler.contains(*identifier))
            })
            .collect();
        let [only] = uses.as_slice() else { continue };
        let Some(pass) = single_pass(*only) else { continue };
        if !reads_name(pass, &name) && !writes_files(scopes, pass) && !repeated_again(*only, declarator) {
            found.push((declarator, format!(
                "Every input is read into `{name}` before the one pass over it, so all of them sit in memory at once and peak memory \
                 grows with the number of inputs. Read and handle one input at a time (read, handle and drop each in one loop), use a \
                 bounded pool for parallel reads, or keep only what the pass needs from each input."
            )));
        }
    }
    for (node, message) in found {
        context.report_range(RULE, node.start(), Some(node.end()), message);
    }
}
