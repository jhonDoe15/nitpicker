//! Where the file gives a value to a name, a field, a list or a call.
use super::*;
use oxc_semantic::SymbolId;

/// The right side of an assignment that hands it on, which `+=` and the like do not.
pub fn assigned_value(assignment: Node) -> Option<Node> {
    let operator = assignment.text("operator")?;
    assignment.node("right").filter(|_| matches!(operator.as_ref(), "=" | "??=" | "||=" | "&&="))
}

/// The values given to a name by `name = value`.
pub fn written_values<'a>(facts: Facts<'a>, symbol: SymbolId) -> Vec<Node<'a>> {
    let references = facts.scopes.references(symbol);
    let assigned = references.iter().filter_map(|reference| {
        let assignment = reference.identifier.parent().filter(|parent| parent.is("AssignmentExpression"))?;
        assigned_value(assignment).filter(|_| assignment.node("left") == Some(reference.identifier))
    });
    assigned.collect()
}

/// The values the file gives a name, at its declaration and later, or the expression itself when it is no name.
pub fn values_of<'a>(facts: Facts<'a>, node: Node<'a>) -> Vec<Node<'a>> {
    let Some(symbol) = variable_of(facts.scopes, node).filter(|_| node.is("Identifier")) else { return vec![node] };
    let definitions = facts.scopes.defs(symbol);
    let started = definitions.iter().filter_map(|definition| {
        definition.node.node("init").filter(|_| definition.node.node("id") == Some(definition.name))
    });
    started.chain(written_values(facts, symbol)).collect()
}

fn is_named(key: Option<Node>, name: &str) -> bool {
    key.and_then(|key| key.name()).as_deref() == Some(name)
}

/// The values the file gives any field of this name: in a class, in an object or by an assignment.
pub fn field_values<'a>(near: Node<'a>, name: &str) -> Vec<Node<'a>> {
    let given = |node: Node<'a>| match node.kind() {
        "PropertyDefinition" => node.node("value").filter(|_| is_named(node.node("key"), name)),
        "Property" if !node.parent().is_some_and(|parent| parent.is("ObjectPattern")) => {
            node.node("value").filter(|_| is_named(node.node("key"), name))
        }
        "AssignmentExpression" => {
            let left = node.node("left").filter(|left| left.is("MemberExpression"));
            node.node("right").filter(|_| is_named(left.and_then(|left| left.node("property")), name))
        }
        _ => None,
    };
    near.view.nodes().filter_map(given).collect()
}

/// The field a name takes out of an object: `cells` in `const { cells } = this` and in `const { cells: shown } = this`.
pub fn field_taken(name: Node) -> Option<String> {
    let bound = name.parent().filter(|parent| parent.is("AssignmentPattern")).unwrap_or(name);
    let property = bound.parent().filter(|parent| parent.is("Property") && !parent.flag("computed"))?;
    property.parent().filter(|pattern| pattern.is("ObjectPattern"))?;
    property.node("key")?.name().map(|key| key.into_owned())
}

/// The functions `this.name(...)` can call: those the file declares under this name in a class or an object.
pub fn method_functions<'a>(callee: Node<'a>) -> Vec<Node<'a>> {
    let own = callee.is("MemberExpression") && callee.node("object").is_some_and(|object| object.is("ThisExpression"));
    let Some(name) = member_name(callee).filter(|_| own) else { return Vec::new() };
    let methods = callee.view.nodes().filter(|node| node.is("MethodDefinition") && is_named(node.node("key"), &name));
    let methods = methods.filter_map(|method| method.node("value"));
    methods.chain(field_values(callee, &name)).filter(|value| is_function(*value)).collect()
}

/// The values a function returns.
pub fn returns_of(function: Node) -> Vec<Node> {
    let Some(body) = function.node("body") else { return Vec::new() };
    if !body.is("BlockStatement") {
        return vec![body];
    }
    let own = |node: &Node| node.ancestors().find(|ancestor| is_function(*ancestor)) == Some(function);
    let returns = body.subtree().filter(|node| node.is("ReturnStatement")).filter(own);
    returns.filter_map(|node| node.node("argument")).collect()
}

/// The list whose method runs this callback: `rows` in `rows.filter(callback)`.
pub fn list_of_callback(callback: Node) -> Option<Node> {
    let call = callback.parent().filter(|call| call.is("CallExpression"))?;
    call.nodes("arguments").first().filter(|first| **first == callback)?;
    called_member(call)?.node("object")
}

/// The list a `for...of` loop takes this declared name from.
pub fn list_of_loop(declarator: Node) -> Option<Node> {
    let declaration = declarator.parent().filter(|_| declarator.is("VariableDeclarator"))?;
    let outer = declaration.parent().filter(|outer| outer.is("ForOfStatement"))?;
    outer.node("right").filter(|_| outer.node("left") == Some(declaration))
}

/// The values put into a list in place: `list.push(value)`, `list.unshift(value)` and `list[at] = value`.
pub fn added(list: Node) -> Vec<Node> {
    let member = list.parent().filter(|parent| parent.is("MemberExpression") && parent.node("object") == Some(list));
    let Some((member, user)) = member.and_then(|member| member.parent().map(|user| (member, user))) else {
        return Vec::new();
    };
    if user.is("AssignmentExpression") && user.node("left") == Some(member) && member.flag("computed") {
        return user.node("right").into_iter().collect();
    }
    let adds = matches!(member_name(member).as_deref(), Some("push" | "unshift"));
    if adds && called_member(user) == Some(member) { user.nodes("arguments") } else { Vec::new() }
}
