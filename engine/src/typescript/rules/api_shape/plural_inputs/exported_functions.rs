//! `exported-functions`: the functions a module exports, the public methods of its exported classes included.
use crate::typescript::rules::support::view::Node;

const FUNCTION_VALUES: [&str; 5] = [
    "FunctionDeclaration",
    "FunctionExpression",
    "ArrowFunctionExpression",
    "TSDeclareFunction",
    "TSEmptyBodyFunctionExpression",
];

fn is_class(node: Node) -> bool {
    node.is("ClassDeclaration") || node.is("ClassExpression")
}

fn is_public_method(member: Node) -> bool {
    let kind = member.text("kind");
    let accessibility = member.text("accessibility");
    (member.is("MethodDefinition") || member.is("TSAbstractMethodDefinition"))
        && matches!(kind.as_deref(), Some("method" | "constructor"))
        && !matches!(accessibility.as_deref(), Some("private" | "protected"))
        && !member.node("key").is_some_and(|key| key.is("PrivateIdentifier"))
        && !member.flag("override")
}

fn value_functions(node: Option<Node>) -> Vec<Node> {
    let Some(node) = node else { return Vec::new() };
    if FUNCTION_VALUES.contains(&node.kind()) {
        return vec![node];
    }
    if !is_class(node) {
        return Vec::new();
    }
    let members = node.node("body").map(|body| body.nodes("body")).unwrap_or_default();
    members
        .into_iter()
        .filter(|member| is_public_method(*member))
        .filter_map(|member| member.node("value"))
        .collect()
}

fn functions_of(node: Node) -> Vec<Node> {
    if node.is("VariableDeclaration") {
        return node
            .nodes("declarations")
            .into_iter()
            .flat_map(|declarator| value_functions(declarator.node("init")))
            .collect();
    }
    value_functions(Some(node))
}

fn declared_names(node: Node) -> Vec<(String, Vec<Node>)> {
    if node.is("VariableDeclaration") {
        return node
            .nodes("declarations")
            .into_iter()
            .filter_map(|declarator| {
                let id = declarator.node("id").filter(|id| id.is("Identifier"))?;
                Some((id.name()?.into_owned(), value_functions(declarator.node("init"))))
            })
            .collect();
    }
    if !(FUNCTION_VALUES.contains(&node.kind()) || is_class(node)) {
        return Vec::new();
    }
    node.node("id")
        .and_then(|id| id.name())
        .map(|name| (name.into_owned(), functions_of(node)))
        .into_iter()
        .collect()
}

fn is_export(node: Node) -> bool {
    node.is("ExportNamedDeclaration") || node.is("ExportDefaultDeclaration")
}

fn local_functions<'v>(program: Node<'v>) -> Vec<(String, Vec<Node<'v>>)> {
    let mut locals: Vec<(String, Vec<Node<'v>>)> = Vec::new();
    for statement in program.nodes("body") {
        let declaration = if is_export(statement) {
            statement.node("declaration")
        } else {
            Some(statement)
        };
        for (name, functions) in declaration.map(declared_names).unwrap_or_default() {
            match locals.iter_mut().find(|(known, _)| *known == name) {
                Some(entry) => entry.1.extend(functions),
                None => locals.push((name, functions)),
            }
        }
    }
    locals
}

fn local<'v>(locals: &[(String, Vec<Node<'v>>)], name: Option<&str>) -> Vec<Node<'v>> {
    locals
        .iter()
        .find(|(known, _)| Some(known.as_str()) == name)
        .map(|(_, functions)| functions.clone())
        .unwrap_or_default()
}

fn exported_from<'v>(statement: Node<'v>, locals: &[(String, Vec<Node<'v>>)]) -> Vec<Node<'v>> {
    let declaration = statement.node("declaration");
    if statement.is("ExportDefaultDeclaration") && declaration.is_some_and(|declaration| declaration.is("Identifier")) {
        return local(
            locals,
            declaration.and_then(|declaration| declaration.name()).as_deref(),
        );
    }
    if statement.is("ExportNamedDeclaration") && declaration.is_none() {
        if statement.node("source").is_some() {
            return Vec::new();
        }
        let specifiers = statement.nodes("specifiers");
        return specifiers
            .into_iter()
            .flat_map(|specifier| {
                local(
                    locals,
                    specifier.node("local").and_then(|local| local.name()).as_deref(),
                )
            })
            .collect();
    }
    match declaration.filter(|_| is_export(statement)) {
        Some(declaration) => functions_of(declaration),
        None => Vec::new(),
    }
}

/// `exportedFunctions`: each exported function once, in the order the module exports them.
pub fn exported_functions(program: Node) -> Vec<Node> {
    let locals = local_functions(program);
    let mut found: Vec<Node> = Vec::new();
    for function in program
        .nodes("body")
        .into_iter()
        .flat_map(|statement| exported_from(statement, &locals))
    {
        if !found.contains(&function) {
            found.push(function);
        }
    }
    found
}

/// `parameterOf`: a parameter's name, its declared type and whether it is optional or has a default.
pub fn parameter_of(parameter: Node) -> (Option<String>, Option<Node>, bool) {
    let inner = if parameter.is("TSParameterProperty") {
        parameter.node("parameter").unwrap_or(parameter)
    } else {
        parameter
    };
    let defaulted = inner.is("AssignmentPattern");
    let target = if defaulted {
        inner.node("left").unwrap_or(inner)
    } else {
        inner
    };
    let name = target
        .name()
        .filter(|_| target.is("Identifier"))
        .map(|name| name.into_owned());
    let annotation = target
        .node("typeAnnotation")
        .and_then(|annotation| annotation.node("typeAnnotation"));
    (name, annotation, defaulted || target.flag("optional"))
}
