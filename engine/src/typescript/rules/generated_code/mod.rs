//! `no-hand-quoted-generated-code`: a value placed between hand-written quotes in a template that builds source
//! code.
use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::{defs, member_name, resolve_constant, string_value, unwrapped};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use regex::Regex;
use std::borrow::Cow;
use std::sync::LazyLock;

const RULE: &str = "no-hand-quoted-generated-code";
const MESSAGE: &str = "A quote, backslash or newline in a value between hand-written quotes in generated code breaks it. Write the value with `JSON.stringify(value)` in place of the quotes (`const x = ${JSON.stringify(name)}`).";
/// `\s` of a JavaScript pattern.
const S: &str = r"[\t\n\x0B\x0C\r \x{a0}\x{1680}\x{2000}-\x{200a}\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}\x{feff}]";
const B: &str = r"(?-u:\b)";
const MESSAGE_OWNERS: [&str; 4] = ["console", "logger", "log", "output"];
const SAFE_PROPERTIES: [&str; 3] = ["length", "size", "index"];
const FUNCTIONS: [&str; 3] = ["ArrowFunctionExpression", "FunctionExpression", "FunctionDeclaration"];

static SOURCE_TEXT: LazyLock<Regex> = LazyLock::new(|| {
    let parts = [
        format!(r#"(?:^|[\n;]){S}*import{S}[^"'\n]*{S}from{S}+["'\x00]"#),
        format!(r#"(?:^|[\n;]){S}*import{S}*["'\x00][^\n]*;"#),
        format!(r"(?:^|[\n;]){S}*export{S}+(?:\*|\{{[^}}]*\}}|(?:default|const|let|function){B})"),
        format!(r#"{B}require\({S}*["'\x00]"#),
        format!(r#"{B}import\({S}*["'\x00]"#),
        format!(r"(?:^|[\n;]){S}*(?:const|let|var){S}(?:{S}|[A-Za-z0-9_$\x00{{}},])*="),
        r#"\.default\(["'\x00]"#.to_string(),
    ];
    Regex::new(&parts.join("|")).expect("pattern")
});
static SPECIFIER_POSITION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"(?:{B}from|{B}import|{B}import\(|{B}require\(|\.default\(|\[|{B}(?:const|let|var){S}+[A-Za-z0-9_$]+{S}*=){S}*$")).expect("pattern")
});
static FIXED_SOURCE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"__dirname|require\.resolve|JSON\.stringify").expect("pattern"));
static SAFE_CALL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)stringify|escape|quote").expect("pattern"));
static SAFE_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:i|j|n|index|count|length|size|line|column|col|port|id)$").expect("pattern"));
static CONSTANT_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Z][A-Z0-9_]+$").expect("pattern"));
static UNSAFE_TEXT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"["'\\\n\r`$]"#).expect("pattern"));
static ERROR_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"Error$").expect("pattern"));

#[derive(PartialEq)]
enum Safety {
    Safe,
    Unsafe,
    Unknown,
}

fn safety(safe: bool) -> Safety {
    if safe { Safety::Safe } else { Safety::Unsafe }
}

/// `calleeNameOf(unwrapped(node))`.
pub fn plain_name(node: Node) -> Option<String> {
    let callee = unwrapped(node);
    if callee.is("Identifier") {
        return callee.name().map(Cow::into_owned);
    }
    let property = callee
        .node("property")
        .filter(|_| callee.is("MemberExpression") && !callee.flag("computed"))?;
    property.name().map(Cow::into_owned)
}

fn cooked(quasi: Option<Node>) -> String {
    match quasi.map(|quasi| quasi.get("value")) {
        Some(Value::Node(index)) => quasi
            .and_then(|quasi| quasi.view.at(index).text("cooked"))
            .map_or_default(Cow::into_owned),
        _ => String::new(),
    }
}

/// `resolveFunction`: the function a name declares, or a `const` holds.
fn resolve_function<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<Node<'s>> {
    if !node.is("Identifier") {
        return None;
    }
    let definitions = defs(scopes, node);
    let [definition] = definitions.as_slice() else {
        return None;
    };
    if definition.kind == DefKind::FunctionName {
        return Some(definition.node);
    }
    let constant = definition.kind == DefKind::Variable
        && definition
            .node
            .parent()
            .and_then(|declaration| declaration.text("kind"))
            .as_deref()
            == Some("const");
    definition
        .node
        .node("init")
        .filter(|init| constant && FUNCTIONS.contains(&init.kind()))
}

struct Check<'c, 'a, 's> {
    scopes: &'c Scopes<'a, 's>,
    text: &'a str,
}

impl<'s> Check<'_, '_, 's> {
    fn source(&self, node: Node) -> &str {
        &self.text[node.start() as usize..node.end() as usize]
    }

    fn safe_constant(&self, node: Node<'s>) -> Safety {
        let Some(constant) = resolve_constant(self.scopes, Some(node)) else {
            return Safety::Unknown;
        };
        if constant.is("CallExpression") {
            return if FIXED_SOURCE.is_match(self.source(constant)) {
                Safety::Safe
            } else {
                Safety::Unknown
            };
        }
        if let Some(text) = string_value(Some(constant)) {
            return safety(!UNSAFE_TEXT.is_match(&text));
        }
        if constant.is("Literal") {
            safety(matches!(constant.get("value"), Value::Number(_)))
        } else {
            Safety::Unknown
        }
    }

    fn safe_value(&self, node: Node<'s>) -> bool {
        let plain = unwrapped(node);
        self.safe_text(plain) || self.scopes.ask(|types| types.value_kind(plain)).is_fixed()
    }

    fn safe_text(&self, plain: Node<'s>) -> bool {
        match self.safe_constant(plain) {
            Safety::Safe => return true,
            Safety::Unsafe => return false,
            Safety::Unknown => {}
        }
        if plain.is("CallExpression") {
            let Some(callee) = plain.node("callee") else {
                return false;
            };
            let name = plain_name(callee).unwrap_or_default();
            let builds = resolve_function(self.scopes, unwrapped(callee))
                .is_some_and(|target| self.source(target).contains("JSON.stringify"));
            return SAFE_CALL.is_match(&name) || name == "Number" || name == "parseInt" || builds;
        }
        if plain.is("MemberExpression") {
            return member_name(plain).is_some_and(|name| SAFE_PROPERTIES.contains(&name.as_str()));
        }
        plain.is("Identifier")
            && plain
                .name()
                .is_some_and(|name| SAFE_NAME.is_match(&name) || CONSTANT_NAME.is_match(&name))
    }
}

fn quoted_between(quasis: &[Option<Node>], index: usize) -> bool {
    let before = cooked(quasis.get(index).copied().flatten());
    let after = cooked(quasis.get(index + 1).copied().flatten());
    ['"', '\''].iter().any(|quote| {
        before.ends_with(*quote)
            && after.starts_with(*quote)
            && SPECIFIER_POSITION.is_match(&before[..before.len() - 1])
    })
}

fn is_message_text(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    if parent.is("ThrowStatement") {
        return true;
    }
    if !parent.is("NewExpression") && !parent.is("CallExpression") {
        return false;
    }
    let Some(callee) = parent.node("callee").map(unwrapped) else {
        return false;
    };
    let owner = if callee.is("MemberExpression") {
        callee.node("object").and_then(plain_name)
    } else {
        None
    };
    ERROR_NAME.is_match(&plain_name(callee).unwrap_or_default())
        || owner.is_some_and(|owner| MESSAGE_OWNERS.contains(&owner.as_str()))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let check = Check {
        scopes,
        text: context.file.text,
    };
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("TemplateLiteral")) {
        if node
            .parent()
            .is_some_and(|parent| parent.is("TaggedTemplateExpression"))
            || is_message_text(node)
        {
            continue;
        }
        let quasis = node.list("quasis");
        let text: Vec<String> = quasis.iter().map(|quasi| cooked(*quasi)).collect();
        if !SOURCE_TEXT.is_match(&text.join("\u{0}")) {
            continue;
        }
        for (index, expression) in node.list("expressions").into_iter().enumerate() {
            let Some(expression) = expression else { continue };
            if quoted_between(&quasis, index) && !check.safe_value(expression) {
                found.push((expression.start(), expression.end()));
            }
        }
    }
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}
