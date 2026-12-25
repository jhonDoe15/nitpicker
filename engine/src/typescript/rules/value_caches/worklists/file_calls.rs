//! The part of `file-calls.mts` that `no-shrinking-worklist-join` uses: the functions a file declares at module level
//! or as class members, and the key a call is looked up by.
use crate::typescript::rules::support::nodes::name_of;
use crate::typescript::rules::support::view::Node;
use std::collections::HashMap;

const MODULE: u32 = u32::MAX;

pub type Key = (u32, String);

fn is_callable(node: Option<Node>) -> Option<Node> {
    node.filter(|node| {
        matches!(
            node.kind(),
            "ArrowFunctionExpression" | "FunctionExpression" | "FunctionDeclaration"
        )
    })
}

fn is_module_level(statement: Option<Node>) -> bool {
    statement.is_some_and(|statement| statement.is("Program") || statement.is("ExportNamedDeclaration"))
}

fn member_entry<'v>(member: Node<'v>, owner: u32) -> Option<(Key, Node<'v>)> {
    if !(member.is("MethodDefinition") || member.is("PropertyDefinition")) || member.flag("computed") {
        return None;
    }
    let name = name_of(member.node("key"))?;
    Some(((owner, name), is_callable(member.node("value"))?))
}

fn module_entry(node: Node) -> Option<(Key, Node)> {
    if node.is("FunctionDeclaration") {
        let id = node.node("id")?;
        return is_module_level(node.parent()).then(|| ((MODULE, id.name().unwrap_or_default().into_owned()), node));
    }
    if node.is("VariableDeclarator") {
        let id = node.node("id").filter(|id| id.is("Identifier"))?;
        let init = is_callable(node.node("init"))?;
        let module = is_module_level(node.parent().and_then(|declaration| declaration.parent()));
        return module.then(|| ((MODULE, id.name().unwrap_or_default().into_owned()), init));
    }
    None
}

/// `fileCalls(program).functions`.
pub fn file_functions(program: Node) -> HashMap<Key, Node> {
    let mut functions = HashMap::new();
    for node in program.descendants() {
        if node.is("ClassBody") {
            let owner = node.parent().map_or(MODULE, |class| class.index);
            for member in node.nodes("body") {
                functions.extend(member_entry(member, owner));
            }
        } else {
            functions.extend(module_entry(node));
        }
    }
    functions
}

/// `enclosingOwner`.
pub fn enclosing_owner(node: Node) -> u32 {
    node.ancestors()
        .find(|ancestor| ancestor.is("ClassBody"))
        .and_then(|body| body.parent())
        .map_or(MODULE, |class| class.index)
}

/// `calledKey`.
pub fn called_key(call: Node, owner: u32) -> Option<Key> {
    let callee = call.node("callee")?;
    if callee.is("Identifier") {
        return Some((MODULE, callee.name().unwrap_or_default().into_owned()));
    }
    let on_this = callee.is("MemberExpression")
        && !callee.flag("computed")
        && callee.node("object").is_some_and(|object| object.is("ThisExpression"));
    on_this.then(|| {
        (
            owner,
            name_of(callee.node("property")).unwrap_or_else(|| "undefined".to_string()),
        )
    })
}
