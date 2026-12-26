//! `naming-convention`: typescript-eslint's rule with the preset's options, minus the PascalCase schema constants and
//! component parameters our filter allows. Options that need types or the `unused` modifier keep the rule in ESLint.
mod allowed;
mod formats;
mod options;
mod scopes;
mod validator;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::nodes::unparenthesized_type;
use crate::typescript::rules::support::view::Node;
use options::{Config, SELECTORS, for_selector, modifier, selector_bit};
use std::collections::HashSet;

const RULE: &str = "naming-convention";
const FUNCTIONS: [&str; 5] = [
    "FunctionDeclaration",
    "TSDeclareFunction",
    "TSEmptyBodyFunctionExpression",
    "FunctionExpression",
    "ArrowFunctionExpression",
];
const FUNCTION_VALUES: [&str; 3] = [
    "ArrowFunctionExpression",
    "FunctionExpression",
    "TSEmptyBodyFunctionExpression",
];

struct Run<'c, 'v> {
    validators: Vec<Vec<&'c Config>>,
    exported: HashSet<(String, u32)>,
    found: Vec<(Node<'v>, String)>,
}

impl<'v> Run<'_, 'v> {
    fn validate(&mut self, selector: &str, node: Node<'v>, modifiers: u32) {
        let index = SELECTORS.iter().position(|known| *known == selector).unwrap_or(0);
        if let Some(problem) = validator::validate(selector, &self.validators[index], node, modifiers) {
            self.found.push((node, problem.message));
        }
    }

    fn member(&mut self, selector: &str, node: Node<'v>, mut modifiers: u32) {
        let Some(key) = node.node("key") else { return };
        if formats::requires_quoting(&validator::original_name(key)) {
            modifiers |= modifier("requiresQuotes");
        }
        self.validate(selector, key, modifiers);
    }
}

fn pattern_identifiers<'v>(pattern: Node<'v>, found: &mut Vec<Node<'v>>) {
    match pattern.kind() {
        "Identifier" => found.push(pattern),
        "ObjectPattern" => {
            for property in pattern.nodes("properties") {
                let inner = if property.is("RestElement") {
                    property.node("argument")
                } else {
                    property.node("value")
                };
                if let Some(inner) = inner {
                    pattern_identifiers(inner, found);
                }
            }
        }
        "ArrayPattern" => pattern
            .nodes("elements")
            .into_iter()
            .for_each(|element| pattern_identifiers(element, found)),
        "AssignmentPattern" => pattern
            .node("left")
            .into_iter()
            .for_each(|left| pattern_identifiers(left, found)),
        "RestElement" => pattern
            .node("argument")
            .into_iter()
            .for_each(|argument| pattern_identifiers(argument, found)),
        _ => {}
    }
}

fn identifiers(pattern: Option<Node>) -> Vec<Node> {
    let mut found = Vec::new();
    if let Some(pattern) = pattern {
        pattern_identifiers(pattern, &mut found);
    }
    found
}

fn is_destructured(id: Node) -> bool {
    let Some(parent) = id.parent() else { return false };
    (parent.is("Property") && parent.flag("shorthand"))
        || (parent.is("AssignmentPattern")
            && parent
                .parent()
                .is_some_and(|property| property.is("Property") && property.flag("shorthand")))
}

fn member_modifiers(node: Node) -> u32 {
    let mut modifiers = if node.node("key").is_some_and(|key| key.is("PrivateIdentifier")) {
        modifier("#private")
    } else {
        node.text("accessibility")
            .map_or(modifier("public"), |accessibility| modifier(&accessibility))
    };
    for (flag, name) in [("static", "static"), ("readonly", "readonly"), ("override", "override")] {
        if node.flag(flag) {
            modifiers |= modifier(name);
        }
    }
    if matches!(
        node.kind(),
        "TSAbstractPropertyDefinition" | "TSAbstractMethodDefinition" | "TSAbstractAccessorProperty"
    ) {
        modifiers |= modifier("abstract");
    }
    modifiers
}

fn value_kind(node: Node<'_>) -> &str {
    node.node("value").map_or("", |value| value.kind())
}

fn async_value(node: Node) -> u32 {
    if node.node("value").is_some_and(|value| value.flag("async")) {
        modifier("async")
    } else {
        0
    }
}

fn function_type_annotation(node: Node) -> bool {
    node.node("typeAnnotation")
        .and_then(|annotation| annotation.node("typeAnnotation"))
        .map(unparenthesized_type)
        .is_some_and(|annotation| annotation.is("TSFunctionType"))
}

fn declared<'v>(
    run: &mut Run<'_, 'v>,
    selector: &str,
    node: Node<'v>,
    id: Node<'v>,
    block: Option<u32>,
    mut modifiers: u32,
) {
    let name = id.name().unwrap_or_default().into_owned();
    if scopes::is_exported(node, &name, block, &run.exported) {
        modifiers |= modifier("exported");
    }
    run.validate(selector, id, modifiers);
}

fn variables<'v>(run: &mut Run<'_, 'v>, node: Node<'v>) {
    let declaration = node.parent();
    let mut base = 0;
    if declaration.and_then(|declaration| declaration.text("kind")).as_deref() == Some("const") {
        base |= modifier("const");
    }
    let program_scope = scopes::is_program_scope(Some(node));
    if program_scope {
        base |= modifier("global");
    }
    for id in identifiers(node.node("id")) {
        let mut modifiers = base;
        if is_destructured(id) {
            modifiers |= modifier("destructured");
        }
        let async_parent = id
            .parent()
            .is_some_and(|parent| parent.flag("async") || parent.node("init").is_some_and(|init| init.flag("async")));
        if async_parent {
            modifiers |= modifier("async");
        }
        match declaration {
            Some(declaration) => declared(
                run,
                "variable",
                declaration,
                id,
                scopes::scope_block(Some(node)),
                modifiers,
            ),
            None => run.validate("variable", id, modifiers),
        }
    }
}

fn parameters<'v>(run: &mut Run<'_, 'v>, node: Node<'v>) {
    for param in node
        .nodes("params")
        .into_iter()
        .filter(|param| !param.is("TSParameterProperty"))
    {
        for id in identifiers(Some(param)) {
            let modifiers = if is_destructured(id) {
                modifier("destructured")
            } else {
                0
            };
            run.validate("parameter", id, modifiers);
        }
    }
}

fn visit<'v>(run: &mut Run<'_, 'v>, node: Node<'v>) {
    let computed = node.flag("computed");
    let kind = node.kind();
    if matches!(kind, "FunctionDeclaration" | "TSDeclareFunction" | "FunctionExpression")
        && let Some(id) = node.node("id")
    {
        let block = if kind == "FunctionExpression" {
            None
        } else {
            scopes::scope_block(node.parent())
        };
        let mut modifiers = if kind != "FunctionExpression" && scopes::is_program_scope(node.parent()) {
            modifier("global")
        } else {
            0
        };
        if node.flag("async") {
            modifiers |= modifier("async");
        }
        declared(run, "function", node, id, block, modifiers);
    }
    if FUNCTIONS.contains(&kind) {
        parameters(run, node);
    }
    match kind {
        "ImportDefaultSpecifier" | "ImportNamespaceSpecifier" | "ImportSpecifier" => {
            let named = node
                .node("imported")
                .is_some_and(|imported| imported.is("Identifier") && imported.name().as_deref() != Some("default"));
            let modifiers = if kind == "ImportNamespaceSpecifier" {
                modifier("namespace")
            } else {
                modifier("default")
            };
            if let (false, Some(local)) = (kind == "ImportSpecifier" && named, node.node("local")) {
                run.validate("import", local, modifiers);
            }
        }
        "VariableDeclarator" => variables(run, node),
        "PropertyDefinition" | "TSAbstractPropertyDefinition" if !computed => {
            if FUNCTION_VALUES.contains(&value_kind(node)) {
                run.member("classMethod", node, member_modifiers(node) | async_value(node));
            } else {
                run.member("classProperty", node, member_modifiers(node));
            }
        }
        "MethodDefinition" | "TSAbstractMethodDefinition" if !computed => match node.text("kind").as_deref() {
            Some("method") => run.member("classMethod", node, member_modifiers(node) | async_value(node)),
            Some("get" | "set") => run.member("classicAccessor", node, member_modifiers(node)),
            _ => {}
        },
        "Property" if !computed => match node.text("kind").as_deref() {
            Some("init") if FUNCTION_VALUES.contains(&value_kind(node)) => {
                run.member("objectLiteralMethod", node, modifier("public") | async_value(node));
            }
            Some("init") if !node.parent().is_some_and(|parent| parent.is("ObjectPattern")) => {
                run.member("objectLiteralProperty", node, modifier("public"));
            }
            Some("get" | "set") => run.member("classicAccessor", node, modifier("public")),
            _ => {}
        },
        "TSMethodSignature" if !computed => run.member("typeMethod", node, modifier("public")),
        "TSPropertySignature" if !computed && function_type_annotation(node) => {
            run.member("typeMethod", node, modifier("public"));
        }
        "TSPropertySignature" if !computed => {
            let readonly = if node.flag("readonly") { modifier("readonly") } else { 0 };
            run.member("typeProperty", node, modifier("public") | readonly);
        }
        "AccessorProperty" | "TSAbstractAccessorProperty" => run.member("autoAccessor", node, member_modifiers(node)),
        "TSParameterProperty" => {
            let modifiers = member_modifiers(node);
            for id in identifiers(node.node("parameter")) {
                run.validate("parameterProperty", id, modifiers);
            }
        }
        "ClassDeclaration" | "ClassExpression" => {
            if let Some(id) = node.node("id") {
                let modifiers = if node.flag("abstract") { modifier("abstract") } else { 0 };
                declared(run, "class", node, id, scopes::scope_block(node.parent()), modifiers);
            }
        }
        "TSEnumDeclaration" => {
            if let Some(id) = node.node("id") {
                declared(run, "enum", node, id, scopes::scope_block(node.parent()), 0);
            }
        }
        "TSEnumMember" => {
            if let Some(id) = node.node("id") {
                let quoted = if formats::requires_quoting(&validator::original_name(id)) {
                    modifier("requiresQuotes")
                } else {
                    0
                };
                run.validate("enumMember", id, quoted);
            }
        }
        "TSInterfaceDeclaration" | "TSTypeAliasDeclaration" => {
            if let Some(id) = node.node("id") {
                let selector = if kind == "TSInterfaceDeclaration" {
                    "interface"
                } else {
                    "typeAlias"
                };
                declared(run, selector, node, id, scopes::scope_block(Some(node)), 0);
            }
        }
        "TSTypeParameter"
            if node
                .parent()
                .is_some_and(|parent| parent.is("TSTypeParameterDeclaration")) =>
        {
            if let Some(name) = node.node("name") {
                run.validate("typeParameter", name, 0);
            }
        }
        _ => {}
    }
}

/// Past white space and comments from `at`.
fn skip_trivia(text: &str, mut at: usize) -> usize {
    let bytes = text.as_bytes();
    loop {
        let rest = &text[at..];
        let trimmed = rest.trim_start();
        at += rest.len() - trimmed.len();
        if trimmed.starts_with("//") {
            at += trimmed
                .find(['\n', '\r', '\u{2028}', '\u{2029}'])
                .unwrap_or(trimmed.len());
        } else if let Some(body) = trimmed.strip_prefix("/*") {
            at += body.find("*/").map_or(trimmed.len(), |end| end + 4);
        } else {
            return at.min(bytes.len());
        }
    }
}

/// Where typescript-estree starts a name: a decorated parameter's name starts after its decorators, which oxc's
/// range takes in.
fn name_start(node: Node, text: &str) -> u32 {
    match node.nodes("decorators").iter().map(Node::end).max() {
        Some(end) => skip_trivia(text, end as usize) as u32,
        None => node.start(),
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let configs = options::configs(context.setting(&format!("{RULE}.options")));
    let validators = SELECTORS
        .iter()
        .map(|selector| for_selector(&configs, selector_bit(selector)))
        .collect();
    let mut run = Run {
        validators,
        exported: scopes::exported_names(view, scopes),
        found: Vec::new(),
    };
    for node in view.nodes() {
        visit(&mut run, node);
    }
    let kept: Vec<(u32, u32, String)> = run
        .found
        .into_iter()
        .filter(|(node, _)| !allowed::is_allowed(*node, scopes))
        .map(|(node, message)| (name_start(node, context.file.text), node.end(), message))
        .collect();
    for (start, end, message) in kept {
        context.report_range(RULE, start, Some(end), message);
    }
}
