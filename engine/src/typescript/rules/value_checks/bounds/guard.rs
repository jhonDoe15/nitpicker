//! `guard-forms.mts` and `enclosing-unit.mts` of the flow support, with the scope lookups the three rules share.
use crate::typescript::js_regex::JsRegex;
use crate::typescript::rules::signatures::{unwrap as unwrap_forms, ASSERTION_FORMS};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

const LEAVES: [&str; 4] = ["ReturnStatement", "ThrowStatement", "ContinueStatement", "BreakStatement"];
const FUNCTIONS: [&str; 3] = ["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"];

pub fn unwrap(node: Node) -> Node {
    unwrap_forms(node, ASSERTION_FORMS)
}

pub fn is_function(node: Node) -> bool {
    FUNCTIONS.contains(&node.kind())
}

/// `leaves`: a return, throw, continue or break in the statement or in the blocks directly inside it.
pub fn leaves(statement: Node) -> bool {
    let mut pending = vec![statement];
    let mut at = 0;
    while at < pending.len() {
        let current = pending[at];
        at += 1;
        if LEAVES.contains(&current.kind()) {
            return true;
        }
        if current.is("BlockStatement") {
            pending.extend(current.nodes("body"));
        }
    }
    false
}

pub fn math_method_of(node: Node) -> Option<String> {
    let callee = node.node("callee").filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"))?;
    callee.node("object").filter(|object| object.is("Identifier") && object.name().as_deref() == Some("Math"))?;
    let property = callee.node("property").filter(|property| property.is("Identifier"))?;
    property.name().map(|name| name.into_owned())
}

/// `escapeText`: the characters `$.*+?()[]{}|\^` get a backslash.
pub fn escape_text(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 8);
    for character in value.chars() {
        if "$.*+?()[]{}|\\^".contains(character) {
            out.push('\\');
        }
        out.push(character);
    }
    out
}

pub fn text_of<'a>(source: &'a str, node: Node) -> &'a str {
    source.get(node.start() as usize..node.end() as usize).unwrap_or_default()
}

/// `new RegExp(pattern, flags).test(text)`; a pattern the matcher does not cover answers no.
pub fn regex_test(pattern: &str, flags: &str, text: &str) -> bool {
    let units: Vec<u16> = text.encode_utf16().collect();
    JsRegex::new(pattern, flags).and_then(|regex| regex.test(&units)).unwrap_or(false)
}

/// ESLint's `{{key}}` interpolation: one pass over the template, so a value is never read again.
pub fn fill(template: &str, data: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(at) = rest.find("{{") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 2..];
        match after.find("}}") {
            Some(close) if !after[..close].contains(['{', '}']) && !after[..close].is_empty() => {
                let key = after[..close].trim();
                match data.iter().find(|(name, _)| *name == key) {
                    Some((_, value)) => out.push_str(value),
                    None => out.push_str(&rest[at..at + 2 + close + 2]),
                }
                rest = &after[close + 2..];
            }
            _ => {
                out.push_str("{{");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Write references a default value adds: ESLint gives a pattern name one write per enclosing `= default`.
fn default_writes(identifier: Node) -> usize {
    let mut current = identifier;
    let mut count = 0;
    while let Some(parent) = current.parent() {
        match parent.kind() {
            "AssignmentPattern" if parent.node("left") == Some(current) => count += 1,
            "Property" if parent.node("value") == Some(current) => {}
            "ObjectPattern" | "ArrayPattern" | "RestElement" => {}
            _ => break,
        }
        current = parent;
    }
    count
}

/// Whether `getScope(identifier)` is a switch scope entered through its discriminant: the reference belongs to the
/// scope outside, so the switch scope does not list it.
/// `getScope(identifier)` is a switch, `with`, class or function scope that does not list the identifier's reference.
pub(crate) fn in_discriminant(identifier: Node) -> bool {
    let mut child = identifier;
    for ancestor in identifier.ancestors() {
        if ancestor.is("SwitchStatement") {
            return ancestor.node("discriminant") == Some(child);
        }
        if ancestor.is("WithStatement") {
            return ancestor.node("object") == Some(child);
        }
        if ancestor.is("Decorator") {
            return outside_decorator(ancestor);
        }
        if scope_hit(ancestor).is_some() {
            return false;
        }
        child = ancestor;
    }
    false
}

/// A decorator of a class or of a parameter: `getScope` gives the class or function scope, which does not list the
/// decorator's references.
fn outside_decorator(decorator: Node) -> bool {
    let Some(owner) = decorator.parent() else { return false };
    if owner.is("ClassDeclaration") || owner.is("ClassExpression") || owner.is("TSParameterProperty") {
        return true;
    }
    owner.parent().is_some_and(|function| is_function(function) && function.nodes("params").contains(&owner))
}

/// ESLint resolves a `var` initializer inside `catch (name)` to the catch parameter, and a write through
/// `satisfies` or stacked wrappers is no write for it.
fn counted_write(identifier: Node, name: &str) -> bool {
    let mut outer = identifier;
    let (mut wrappers, mut satisfies) = (0, false);
    while let Some(parent) = outer.parent().filter(|parent| parent.node("expression") == Some(outer)) {
        match parent.kind() {
            "TSSatisfiesExpression" => satisfies = true,
            "TSAsExpression" | "TSNonNullExpression" | "TSTypeAssertion" => {}
            _ => break,
        }
        wrappers += 1;
        outer = parent;
    }
    let target = outer.parent().is_some_and(|parent| parent.is("UpdateExpression") || (parent.is("AssignmentExpression") && parent.node("left") == Some(outer)));
    if target && (satisfies || wrappers > 1) {
        return false;
    }
    !catch_var_init(identifier, name)
}

fn catch_var_init(identifier: Node, name: &str) -> bool {
    let mut declarator = None;
    for ancestor in identifier.ancestors() {
        match ancestor.kind() {
            "VariableDeclarator" => declarator = Some(ancestor),
            "ObjectPattern" | "ArrayPattern" | "Property" | "AssignmentPattern" | "RestElement" if declarator.is_none() => {}
            _ => break,
        }
    }
    let Some(declarator) = declarator else { return false };
    if !declarator.node("id").is_some_and(|id| id.start() <= identifier.start() && identifier.end() <= id.end()) {
        return false;
    }
    if declarator.parent().and_then(|declaration| declaration.text("kind")).as_deref() != Some("var") {
        return false;
    }
    for ancestor in declarator.ancestors() {
        if is_function(ancestor) {
            return false;
        }
        if ancestor.is("CatchClause") {
            return ancestor.node("param").is_some_and(|param| param.is("Identifier") && param.name().as_deref() == Some(name));
        }
    }
    false
}

/// `soleInitializer`: the initializer of a variable with one definition and one write.
pub fn sole_initializer<'v>(scopes: &Scopes<'_, 'v>, identifier: Node<'v>) -> Option<Node<'v>> {
    if in_discriminant(identifier) {
        return None;
    }
    let symbol = scopes.variable_named(identifier)?;
    let definitions = scopes.defs(symbol);
    let name = identifier.name().unwrap_or_default();
    let writes: usize = scopes.references(symbol).iter().filter(|reference| reference.write && counted_write(reference.identifier, &name)).map(|reference| 1 + default_writes(reference.identifier)).sum();
    match definitions.as_slice() {
        [definition] if writes == 1 && definition.kind == DefKind::Variable => definition.node.node("init"),
        _ => None,
    }
}

fn scope_hit<'v>(ancestor: Node<'v>) -> Option<Node<'v>> {
    match ancestor.kind() {
        "FunctionDeclaration" | "FunctionExpression" | "ArrowFunctionExpression" | "ClassDeclaration" | "ClassExpression" | "StaticBlock" | "TSModuleDeclaration" | "Program" | "CatchClause" | "SwitchStatement" | "TSEnumDeclaration" | "WithStatement" => Some(ancestor),
        "BlockStatement" => match ancestor.parent() {
            Some(parent) if is_function(parent) && parent.node("body") == Some(ancestor) => None,
            Some(parent) if parent.is("CatchClause") && parent.node("body") == Some(ancestor) => Some(parent),
            _ => Some(ancestor),
        },
        "ForStatement" => ancestor.node("init").filter(|init| lexical(*init)).map(|_| ancestor),
        "ForInStatement" | "ForOfStatement" => ancestor.node("left").filter(|left| lexical(*left)).map(|_| ancestor),
        _ => None,
    }
}

/// The node whose scope holds a name written at this node, as `sourceCode.getScope(node).block` has it.
fn scope_block(node: Node) -> Node {
    node.ancestors().find_map(scope_hit).unwrap_or(node)
}

fn dotted_namespace(node: Node) -> bool {
    node.is("TSModuleDeclaration") && node.node("id").is_some_and(|id| id.is("TSQualifiedName"))
}

fn lexical(node: Node) -> bool {
    node.is("VariableDeclaration") && node.text("kind").as_deref() != Some("var")
}

/// `getScope(identifier).set.get(identifier.name)?.defs[0]` as a variable declarator's initializer.
pub fn own_initializer<'v>(scopes: &Scopes<'_, 'v>, identifier: Node<'v>) -> Option<Node<'v>> {
    let name = identifier.name()?;
    let symbol = scopes.variable_by_name(&name, identifier.start())?;
    let definitions = scopes.defs(symbol);
    let first = definitions.first()?;
    let here = scope_block(identifier);
    let block = match scopes.scope_of(symbol) {
        Some((_, block)) => block,
        None if dotted_namespace(here) => scope_block(first.node),
        None => return None,
    };
    if block != here {
        return None;
    }
    if first.kind == DefKind::Variable { first.node.node("init") } else { None }
}

/// `enclosingUnit`: the function a node is in, or the outermost statement around it.
pub fn enclosing_unit(node: Node) -> Node {
    let chain: Vec<Node> = node.ancestors().filter(|ancestor| !ancestor.is("Program")).collect();
    chain.iter().find(|ancestor| is_function(**ancestor)).or(chain.last()).copied().unwrap_or(node)
}

/// Where typescript-estree starts a program: at its first token.
pub fn first_token(text: &str) -> usize {
    let mut at = if text.starts_with("#!") { text.find(['\n', '\r', '\u{2028}', '\u{2029}']).unwrap_or(text.len()) } else { 0 };
    loop {
        let rest = &text[at..];
        let Some(next) = rest.chars().next() else { return at };
        if next.is_whitespace() || next == '\u{FEFF}' || next == '\u{200B}' {
            at += next.len_utf8();
        } else if rest.starts_with("//") {
            at += rest.find(['\n', '\r', '\u{2028}', '\u{2029}']).unwrap_or(rest.len());
        } else if rest.starts_with("/*") {
            at += rest[2..].find("*/").map_or(rest.len(), |close| close + 4);
        } else {
            return at;
        }
    }
}

/// `sourceCode.getText(node)`, a program from its first token.
pub fn node_text<'a>(source: &'a str, node: Node) -> &'a str {
    if node.is("Program") {
        let start = first_token(source).min(node.end() as usize);
        return source.get(start..node.end() as usize).unwrap_or_default();
    }
    text_of(source, node)
}
