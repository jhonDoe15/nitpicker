//! DefaultLocale: a formatting call or constructor that silently takes the default locale of the JVM.
use super::Context;
use super::fixes::Fix;
use super::locale_fix;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{children, parent};
use crate::java::helpers::{arguments, declarators, has_modifier};
use crate::java::types::model::Type;
use std::sync::LazyLock;
use tree_sitter::Node;

const NAME: &str = "DefaultLocale";
const SUMMARY: &str =
    "Implicit use of the JVM default locale, which can result in differing behaviour between JVM executions.";
const STRING: &str = "java.lang.String";
const PATTERN_AND_ARGUMENTS: [&str; 2] = [STRING, "java.lang.Object[]"];
static ALLOWED: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"%([%n]|([0-9]+\$|<)?-?[0-9]*(\.[0-9]+)?[bhsc]|([0-9]+\$|<)?[-#0]*[0-9]*[xX])").unwrap()
});

const NAMES: [&str; 20] = [
    "format",
    "printf",
    "formatted",
    "getSymbol",
    "getCharacterInstance",
    "getLineInstance",
    "getSentenceInstance",
    "getWordInstance",
    "getInstance",
    "getCompactNumberInstance",
    "getCurrencyInstance",
    "getIntegerInstance",
    "getNumberInstance",
    "getPercentInstance",
    "ofPattern",
    "toFormatter",
    "getDateInstance",
    "getTimeInstance",
    "getDateTimeInstance",
    "getBundle",
];
const BREAKS: [&str; 4] = [
    "getCharacterInstance",
    "getLineInstance",
    "getSentenceInstance",
    "getWordInstance",
];
const NUMBERS: [&str; 6] = [
    "getCompactNumberInstance",
    "getCurrencyInstance",
    "getInstance",
    "getIntegerInstance",
    "getNumberInstance",
    "getPercentInstance",
];
const FORMATTER: [&[&str]; 9] = [
    &[],
    &[STRING],
    &[STRING, STRING],
    &["java.lang.Appendable"],
    &["java.io.File"],
    &["java.io.File", STRING],
    &["java.io.PrintStream"],
    &["java.io.OutputStream"],
    &["java.io.OutputStream", STRING],
];

/// The value of a constant string, a final local variable with a constant value included.
fn constant(context: &Context, expression: Node) -> Option<String> {
    let expression = crate::java::types::expr::unwrap(expression);
    if let Some(super::consts::Const::Str(value)) = super::consts::constant(context, expression) {
        return Some(value);
    }
    match expression.kind() {
        "binary_expression" if context.text(expression.child_by_field_name("operator")?) == "+" => {
            let left = constant(context, expression.child_by_field_name("left")?)?;
            let right = constant(context, expression.child_by_field_name("right")?)?;
            crate::java::types::constant::joined(&left, &right)
        }
        "identifier" => {
            let (statement, declarator) = declared_local(context, expression)?;
            let value = declarator.child_by_field_name("value");
            constant(context, value.filter(|_| has_modifier(statement, "final"))?)
        }
        _ => None,
    }
}

/// The statement and declarator of the local variable `usage` names.
fn declared_local<'t>(context: &Context, usage: Node<'t>) -> Option<(Node<'t>, Node<'t>)> {
    let name = context.text(usage);
    let is_named = |declarator: &Node| {
        let written = declarator.child_by_field_name("name");
        written.is_some_and(|written| context.text(written) == name)
    };
    let mut inner = usage;
    while let Some(scope) = parent(inner) {
        let is_before =
            |part: &Node| part.kind() == "local_variable_declaration" && part.end_byte() <= usage.start_byte();
        let found = children(scope)
            .into_iter()
            .filter(is_before)
            .find_map(|statement| Some((statement, declarators(statement).into_iter().find(is_named)?)));
        if found.is_some() {
            return found;
        }
        if matches!(scope.kind(), "class_body" | "lambda_expression") && !context.resolver.is_variable(usage, name) {
            return None;
        }
        inner = scope;
    }
    None
}

fn literal(node: Node) -> bool {
    node.kind().ends_with("_literal") || matches!(node.kind(), "true" | "false" | "string_literal" | "text_block")
}

/// The pattern has a conversion that depends on the locale, or an argument formats itself.
fn locale_matters(context: &Context, pattern: Node, rest: &[Node]) -> bool {
    if constant(context, pattern).is_some_and(|value| ALLOWED.replace_all(&value, "").contains('%')) {
        return true;
    }
    let index = context.resolver.index;
    rest.iter().any(|argument| {
        !literal(*argument)
            && context.resolver.type_of(*argument).is_some_and(|kind| {
                matches!(kind, Type::Class(..)) && index.is_subtype(&kind.erased().name(), "java.util.Formattable")
            })
    })
}

/// Whether every field of a `DateTimeFormatter` pattern prints digits or an offset, the same in every locale. Text
/// fields (`MMM`, `E`, `a`, `G`, `z`) and the week fields (`Y`, `w`, `W`, `e`, `c`) follow the locale.
fn numeric_pattern(pattern: &str) -> bool {
    let mut letters = pattern.chars().peekable();
    let mut quoted = false;
    while let Some(letter) = letters.next() {
        if letter == '\'' {
            quoted = !quoted;
            continue;
        }
        if quoted || !letter.is_ascii_alphabetic() {
            continue;
        }
        let mut count = 1;
        while letters.next_if_eq(&letter).is_some() {
            count += 1;
        }
        let numeric = match letter {
            'y' | 'u' | 'd' | 'D' | 'F' | 'g' | 'h' | 'H' | 'k' | 'K' | 'm' | 's' | 'S' | 'A' | 'n' | 'N' | 'V'
            | 'X' | 'x' | 'p' => true,
            'M' | 'L' | 'Q' | 'q' => count <= 2,
            'Z' => count != 4,
            _ => false,
        };
        if !numeric {
            return false;
        }
    }
    true
}

/// Whether the formatter a call builds is handed straight on to `localizedBy` or `withLocale`.
fn localized(context: &Context, call: Node) -> bool {
    let mut at = call;
    while let Some(outer) = parent(at) {
        if outer.kind() == "method_invocation" && outer.child_by_field_name("object") == Some(at) {
            if outer
                .child_by_field_name("name")
                .is_some_and(|name| matches!(context.text(name), "localizedBy" | "withLocale"))
            {
                return true;
            }
        } else if outer.kind() != "parenthesized_expression" {
            break;
        }
        at = outer;
    }
    false
}

fn system_stream(context: &Context, call: Node) -> bool {
    let Some(object) = call.child_by_field_name("object") else {
        return false;
    };
    let object = crate::java::types::expr::unwrap(object);
    match object.kind() {
        "field_access" => {
            let field = object
                .child_by_field_name("field")
                .map_or_default(|field| context.text(field));
            let owner = object
                .child_by_field_name("object")
                .filter(|owner| matches!(owner.kind(), "identifier" | "field_access"));
            matches!(field, "out" | "err")
                && owner.is_some_and(|owner| {
                    context.resolver.class_name(owner, context.text(owner)).as_deref() == Some("java.lang.System")
                        && !context.resolver.is_variable(owner, context.text(owner))
                })
        }
        "identifier" => {
            let name = context.text(object);
            matches!(name, "out" | "err") && static_system(context, object, name)
        }
        _ => false,
    }
}

fn static_system(context: &Context, usage: Node, name: &str) -> bool {
    let scope = context.resolver.scope;
    let imported = scope.static_single.get(name).is_some_and(|from| {
        from.iter()
            .any(|owner| owner == "java.lang.System" || owner == "System")
    }) || scope.static_on_demand.iter().any(|owner| owner == "java.lang.System");
    imported && !local(usage, name, context)
}

fn local(usage: Node, name: &str, context: &Context) -> bool {
    let mut found = false;
    let mut inner = usage;
    while let Some(scope) = parent(inner) {
        for statement in children(scope)
            .into_iter()
            .filter(|part| part.kind() == "local_variable_declaration" && part.end_byte() <= usage.start_byte())
        {
            found |= declarators(statement).iter().any(|declarator| {
                declarator
                    .child_by_field_name("name")
                    .is_some_and(|written| context.text(written) == name)
            });
        }
        inner = scope;
    }
    found
}

fn call_fixes(context: &Context, node: Node, name: &str, is_static: bool, owner: &str) -> Vec<Fix> {
    use locale_fix::{DISPLAYING, FORMATTING, PLAIN, appended, prepended};
    match name {
        "format" | "printf" if owner == "java.text.MessageFormat" => locale_fix::message_format(context, node),
        "format" | "printf" => prepended(context, node, &FORMATTING),
        "formatted" => locale_fix::formatted(context, node),
        "getSymbol" => appended(context, node, &DISPLAYING),
        "getDateInstance" | "getTimeInstance" | "getDateTimeInstance" => locale_fix::date_format(context, node, name),
        "getInstance" if owner == "java.text.DateFormat" => locale_fix::date_format(context, node, name),
        "getBundle" => locale_fix::resource_bundle(context, node),
        _ if BREAKS.contains(&name) || (name == "getInstance" && owner == "java.text.Collator") => {
            appended(context, node, &PLAIN)
        }
        _ if is_static || name == "toFormatter" => appended(context, node, &FORMATTING),
        _ => Vec::new(),
    }
}

fn call(context: &Context, node: Node) {
    let name = node
        .child_by_field_name("name")
        .map_or_default(|name| context.text(name));
    if !NAMES.contains(&name) {
        return;
    }
    let Some(resolved) = context.resolver.resolve_call(node) else {
        return;
    };
    let method = &resolved.method;
    let object = node.child_by_field_name("object");
    let called = Called {
        context,
        node,
        name,
        owner: match object {
            Some(object) if object.kind() != "super" => resolved.receiver.erased().name(),
            _ => resolved.declaring.clone(),
        },
        formals: method.parameters.iter().map(Type::name).collect(),
    };
    let found = if method.is_static {
        called.is_localized_static()
    } else {
        called.is_localized_instance()
    };
    if found {
        let at = node.child_by_field_name("arguments").unwrap_or(node).start_byte();
        let fixes = call_fixes(context, node, name, method.is_static, &called.owner);
        context.report_fixed(NAME, node, at, SUMMARY, &fixes);
    }
}

/// A call to a method that has an overload with a locale.
struct Called<'a, 'c, 't> {
    context: &'a Context<'c>,
    node: Node<'t>,
    name: &'a str,
    owner: String,
    formals: Vec<String>,
}

impl Called<'_, '_, '_> {
    fn takes(&self, wanted: &[&str]) -> bool {
        self.formals.iter().map(String::as_str).eq(wanted.iter().copied())
    }

    fn formats(&self) -> bool {
        let given = arguments(self.node);
        self.takes(&PATTERN_AND_ARGUMENTS)
            && given
                .split_first()
                .is_some_and(|(pattern, given)| locale_matters(self.context, *pattern, given))
    }

    fn is_localized_instance(&self) -> bool {
        let context = self.context;
        let under = |above: &str| context.resolver.index.is_subtype(&self.owner, above);
        match self.name {
            "format" | "printf" => {
                (under("java.io.PrintStream") || under("java.io.PrintWriter"))
                    && !system_stream(context, self.node)
                    && self.formats()
            }
            "formatted" => {
                let pattern = self.node.child_by_field_name("object");
                self.owner == STRING
                    && pattern.is_some_and(|pattern| locale_matters(context, pattern, &arguments(self.node)))
            }
            "getSymbol" => self.owner == "java.util.Currency" && self.formals.is_empty(),
            "toFormatter" => under("java.time.format.DateTimeFormatterBuilder") && self.formals.is_empty(),
            _ => false,
        }
    }

    fn is_localized_static(&self) -> bool {
        let (owner, has_none) = (self.owner.as_str(), self.formals.is_empty());
        match (self.name, owner) {
            ("format", STRING | "java.text.MessageFormat") => self.formats(),
            ("ofPattern", "java.time.format.DateTimeFormatter") => {
                self.takes(&[STRING]) && (localized(self.context, self.node) || !self.has_numeric_pattern())
            }
            ("getBundle", "java.util.ResourceBundle") => {
                self.takes(&[STRING])
                    || self.takes(&[STRING, "java.util.ResourceBundle.Control"])
                    || self.takes(&[STRING, "java.lang.Module"])
            }
            ("getDateInstance" | "getTimeInstance", "java.text.DateFormat") => has_none || self.takes(&["int"]),
            ("getDateTimeInstance", "java.text.DateFormat") => has_none || self.takes(&["int", "int"]),
            (name, "java.text.BreakIterator") => has_none && BREAKS.contains(&name),
            (name, "java.text.NumberFormat") => has_none && NUMBERS.contains(&name),
            (
                "getInstance",
                "java.text.Collator"
                | "java.text.DateFormatSymbols"
                | "java.text.DecimalFormatSymbols"
                | "java.text.DateFormat",
            ) => has_none,
            _ => false,
        }
    }

    fn has_numeric_pattern(&self) -> bool {
        let given = arguments(self.node);
        let pattern = given.first().and_then(|pattern| constant(self.context, *pattern));
        pattern.is_some_and(|pattern| numeric_pattern(&pattern))
    }
}

fn creation(context: &Context, node: Node) {
    let written = node
        .child_by_field_name("type")
        .map_or_default(|kind| context.text(kind));
    let simple = written.rsplit('.').next().unwrap_or(written);
    if !matches!(
        simple,
        "MessageFormat"
            | "DateFormatSymbols"
            | "DecimalFormatSymbols"
            | "DecimalFormat"
            | "SimpleDateFormat"
            | "Formatter"
    ) {
        return;
    }
    if children(node).iter().any(|part| part.kind() == "class_body") {
        return;
    }
    let Some((resolved, _)) = context.resolver.call_formals(node) else {
        return;
    };
    let formals: Vec<String> = resolved.method.parameters.iter().map(Type::name).collect();
    let takes = |wanted: &[&str]| formals.iter().map(String::as_str).eq(wanted.iter().copied());
    let found = match resolved.declaring.as_str() {
        "java.text.MessageFormat" => takes(&[STRING]),
        "java.text.DateFormatSymbols" | "java.text.DecimalFormatSymbols" => formals.is_empty(),
        "java.text.DecimalFormat" | "java.text.SimpleDateFormat" => formals.is_empty() || takes(&[STRING]),
        "java.util.Formatter" => FORMATTER.iter().any(|wanted| takes(wanted)),
        _ => false,
    };
    if found {
        let at = children(node)
            .into_iter()
            .find(|part| part.kind() == "new")
            .map_or(node.start_byte(), |word| word.start_byte());
        let fixes = match resolved.declaring.as_str() {
            "java.text.DecimalFormat" => locale_fix::decimal_format(context, node),
            "java.text.SimpleDateFormat" => locale_fix::simple_date_format(context, node),
            "java.util.Formatter" => locale_fix::formatter(context, node),
            _ => locale_fix::appended(context, node, &locale_fix::FORMATTING),
        };
        context.report_fixed(NAME, node, at, SUMMARY, &fixes);
    }
}

pub fn default_locale(context: &Context, node: Node) {
    match node.tag() {
        "method_invocation" => call(context, node),
        "object_creation_expression" => creation(context, node),
        _ => {}
    }
}
