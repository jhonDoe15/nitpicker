//! PREDICTABLE_RANDOM: a generator whose numbers can be guessed. SpotBugs reports every call that builds a
//! `java.util.Random`, including the constructor of a class that extends it, and every `ThreadLocalRandom.current()`
//! and `Math.random()`. It has no method label, so code in lambdas counts too. The engine reports only generators
//! whose numbers may become a secret (see `may_make_a_secret`).
//! PREDICTABLE_RANDOM_SCALA is the same for `scala.util.Random` (lab on Java stubs of its Scaladoc surface): every
//! call that builds one, and every `next*` method called on its module, `Random$.MODULE$.nextInt()`. A method called
//! on another `scala.util.Random` and the static forwarders of the companion class are quiet.
use super::super::Context;
use crate::engine::source::children;
use tree_sitter::Node;

const RANDOM: &str = "java.util.Random";
const SCALA: &str = "scala.util.Random";
pub const SCALA_RULE: &str = "PREDICTABLE_RANDOM_SCALA";

fn report(context: &Context, at: Node, generator: &str) {
    for label in super::super::place::methods(context, at) {
        report_in(context, at, generator, &label);
    }
}

/// Two generators of one method on one line are one finding.
fn report_in(context: &Context, at: Node, generator: &str, label: &str) {
    let scala = generator.starts_with(SCALA);
    let (rule, message) = if scala {
        (SCALA_RULE, format!("This Scala random generator ({generator}) is predictable"))
    } else {
        ("PREDICTABLE_RANDOM", format!("This random generator ({generator}) is predictable"))
    };
    let place = super::super::place::function(label);
    let line = context.line(at);
    let same = |found: &crate::engine::finding::Finding| found.rule == rule && found.line == line && found.symbol.as_deref() == Some(place.as_str());
    if context.out.borrow().iter().any(|found| same(found) && found.message == message) {
        return;
    }
    context.report_listed(rule, at, context.line(at), message, place, 2, vec![generator.to_string()]);
}

/// What a call or creation builds or hands out, when it is a predictable generator.
pub fn generator(context: &Context, node: Node) -> Option<&'static str> {
    let resolver = context.resolver;
    match node.kind() {
        "object_creation_expression" => {
            let made = node.child_by_field_name("type").and_then(|written| resolver.type_node(written))?.name();
            (made == RANDOM).then_some(RANDOM)
        }
        "method_invocation" => {
            let name = context.text(node.child_by_field_name("name")?);
            if !matches!(name, "current" | "random") {
                return None;
            }
            let found = resolver.resolve_call(node)?;
            match (found.declaring.as_str(), name) {
                ("java.util.concurrent.ThreadLocalRandom", "current") => Some("java.util.concurrent.ThreadLocalRandom"),
                ("java.lang.Math", "random") => Some("java.lang.Math.random()"),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Words that name a value an attacker must not guess.
const SECRET_WORDS: &[&str] = &[
    "token", "tokens", "password", "passwords", "passwd", "pwd", "secret", "secrets", "salt", "nonce", "key", "keys", "session",
    "otp", "code", "codes", "csrf", "uuid", "id", "ids", "pin", "iv", "credential", "credentials", "auth", "captcha", "reset",
    "invite", "invitation", "sid", "jwt", "challenge", "activation", "verification", "signature", "apikey", "passcode",
];

/// Parts of a run-together lower-case name that still name a secret (`apikey`, `resetpassword`).
const SECRET_PARTS: &[&str] = &["password", "passwd", "passcode", "secret", "token", "apikey", "nonce", "csrf"];

const STATEMENTS: &[&str] = &[
    "expression_statement", "local_variable_declaration", "return_statement", "field_declaration", "if_statement", "for_statement",
    "while_statement", "constant_declaration",
];

/// The words of a name, split at `_`, at digits, before an upper-case letter that follows a lower-case one and before
/// the last capital of an acronym (`OTPCode` is `otp` and `code`); digits are dropped.
fn words(name: &str) -> Vec<String> {
    let letters: Vec<char> = name.chars().collect();
    let mut found = Vec::new();
    let mut word = String::new();
    for (at, letter) in letters.iter().enumerate() {
        let previous = at.checked_sub(1).map(|before| letters[before]);
        let next = letters.get(at + 1);
        let after_lower = previous.is_some_and(|before| before.is_ascii_lowercase());
        let acronym_end = previous.is_some_and(|before| before.is_ascii_uppercase()) && next.is_some_and(|after| after.is_ascii_lowercase());
        let split = !letter.is_ascii_alphabetic() || (letter.is_ascii_uppercase() && (after_lower || acronym_end));
        if split && !word.is_empty() {
            found.push(std::mem::take(&mut word));
        }
        if letter.is_ascii_alphabetic() {
            word.push(letter.to_ascii_lowercase());
        }
    }
    found.extend((!word.is_empty()).then_some(word));
    found
}

fn names_a_secret(name: &str) -> bool {
    words(name).iter().any(|word| SECRET_WORDS.contains(&word.as_str()) || SECRET_PARTS.iter().any(|part| word.contains(part)))
}

/// Whether the statement around the node, the method or constructor that holds it, or a class around it names a
/// secret.
fn around_a_secret(context: &Context, node: Node) -> bool {
    let statement = crate::engine::source::ancestor(node, STATEMENTS);
    let mut named = false;
    if let Some(statement) = statement {
        crate::engine::source::walk(statement, |part| named |= part.kind() == "identifier" && names_a_secret(context.text(part)));
    }
    let named_secret = |declaration: Node| declaration.child_by_field_name("name").is_some_and(|name| names_a_secret(context.text(name)));
    let mut at = crate::engine::source::parent(node);
    while let Some(place) = at {
        let declares = matches!(place.kind(), "method_declaration" | "constructor_declaration" | "class_declaration" | "record_declaration" | "enum_declaration");
        named |= declares && named_secret(place);
        at = crate::engine::source::parent(place);
    }
    named
}

/// The variable a generator or a number it makes is stored in: `Random random = new Random();`,
/// `this.random = new Random();`, `int n = (int) (Math.random() * 1e6);`, `int n = new Random().nextInt();`.
fn stored_in(context: &Context, node: Node) -> Option<String> {
    let mut value = node;
    let mut holder = crate::engine::source::parent(node)?;
    loop {
        let wraps = matches!(holder.kind(), "cast_expression" | "parenthesized_expression" | "binary_expression")
            || (holder.kind() == "method_invocation" && holder.child_by_field_name("object").is_some_and(|object| object.id() == value.id()));
        if !wraps {
            break;
        }
        value = holder;
        holder = crate::engine::source::parent(holder)?;
    }
    let target = match holder.kind() {
        "variable_declarator" => holder.child_by_field_name("name"),
        "assignment_expression" => holder.child_by_field_name("left").map(|left| left.child_by_field_name("field").unwrap_or(left)),
        _ => None,
    }?;
    Some(context.text(target).to_string())
}

/// A seed that asks for the same numbers on every run: a literal or a constant (`new Random(42)`, `new Random(SEED)`).
/// A clock or a value read at run time does not.
fn repeatable_seed(context: &Context, node: Node) -> bool {
    let Some(list) = node.child_by_field_name("arguments") else { return false };
    let arguments: Vec<Node> = crate::engine::source::named_children(list).into_iter().filter(|part| !part.kind().ends_with("comment")).collect();
    let [seed] = arguments.as_slice() else { return false };
    let mut seed = *seed;
    while matches!(seed.kind(), "parenthesized_expression" | "cast_expression" | "unary_expression") {
        let Some(inner) = seed.child_by_field_name("value").or_else(|| seed.child_by_field_name("operand")).or_else(|| seed.named_child(0)) else { break };
        seed = inner;
    }
    let constant = |name: &str| name.len() > 1 && name.chars().all(|letter| letter.is_ascii_uppercase() || letter.is_ascii_digit() || letter == '_');
    match seed.kind() {
        "decimal_integer_literal" | "hex_integer_literal" | "octal_integer_literal" | "binary_integer_literal" => true,
        "identifier" => constant(context.text(seed)),
        "field_access" => seed.child_by_field_name("field").is_some_and(|field| constant(context.text(field))),
        _ => false,
    }
}

/// FindSecBugs reports every predictable generator, though its message says jitter and sampling are fine. The engine
/// reports one only where its numbers may become a secret: `new Random(seed)` with a literal or constant seed asks for
/// repeatable numbers and is never reported; otherwise the generator, or the variable it or its number is stored in
/// wherever that is used, must sit in a statement, method or class whose names speak of a token, password, key,
/// salt, nonce, session, code, id or another secret.
fn may_make_a_secret(context: &Context, node: Node) -> bool {
    if node.kind() == "object_creation_expression" && repeatable_seed(context, node) {
        return false;
    }
    if around_a_secret(context, node) {
        return true;
    }
    let Some(variable) = stored_in(context, node) else { return false };
    let mut used = false;
    crate::engine::source::walk(context.file.tree.root_node(), |part| {
        used |= part.kind() == "identifier" && context.text(part) == variable.as_str() && around_a_secret(context, part);
    });
    used
}

/// The Scala generator a call or creation builds or uses: `new scala.util.Random(..)`, or a `next*` method of the
/// module.
fn scala(context: &Context, node: Node) -> Option<String> {
    let resolver = context.resolver;
    match node.kind() {
        "object_creation_expression" => {
            let made = node.child_by_field_name("type").and_then(|written| resolver.type_node(written))?.name();
            (made == SCALA).then(|| SCALA.to_string())
        }
        "method_invocation" => {
            let name = context.text(node.child_by_field_name("name")?);
            if !name.starts_with("next") {
                return None;
            }
            let found = resolver.resolve_call(node)?;
            let module = matches!(&found.receiver, crate::java::types::model::Type::Class(owner, _) if owner == "scala.util.Random$");
            (module && !found.method.is_static).then(|| format!("{SCALA}.{name}()"))
        }
        _ => None,
    }
}

/// A `Random` made as an anonymous class is built inside the constructor javac writes for that class.
pub fn check(context: &Context, node: Node) {
    let Some(generator) = generator(context, node).map(str::to_string).or_else(|| scala(context, node)) else { return };
    if super::super::hardened() && !may_make_a_secret(context, node) {
        return;
    }
    let generator = generator.as_str();
    let anonymous = children(node).iter().any(|part| part.kind() == "class_body");
    match context.resolver.scope.names.get(&node.id()).filter(|_| anonymous) {
        Some(own) => report_in(context, node, generator, &super::super::names::anonymous(context, own, node)),
        None => report(context, node, generator),
    }
}

/// A named class that extends `Random` directly: each of its constructors calls `Random`'s, written or not.
pub fn subclass(context: &Context, class: Node) {
    for generator in [RANDOM, SCALA] {
        for (at, label) in super_calls(context, class, generator) {
            report_in(context, at, generator, &label);
        }
    }
}

/// Where the constructors of a named class that extends a class directly call that class's constructor, with the
/// label of each constructor: the `super(...)` call, the name of a constructor that calls none, or the `class`
/// keyword for the constructor javac writes.
pub fn super_calls<'a>(context: &Context, class: Node<'a>, superclass: &str) -> Vec<(Node<'a>, String)> {
    if class.kind() != "class_declaration" {
        return Vec::new();
    }
    let Some(extended) = class.child_by_field_name("superclass").and_then(|written| written.named_child(0)) else { return Vec::new() };
    if context.resolver.type_node(extended).is_none_or(|kind| kind.name() != superclass) {
        return Vec::new();
    }
    let Some(body) = class.child_by_field_name("body") else { return Vec::new() };
    let Some(own) = context.resolver.scope.names.get(&class.id()) else { return Vec::new() };
    let label = |member: Node| super::member_label(context, own, class, member).unwrap_or_default();
    let constructors: Vec<Node> = children(body).into_iter().filter(|member| member.kind() == "constructor_declaration").collect();
    let mut found = Vec::new();
    if constructors.is_empty() {
        let keyword = children(class).into_iter().find(|part| part.kind() == "class").unwrap_or(class);
        found.push((keyword, label(class)));
    }
    for constructor in constructors {
        let first = constructor.child_by_field_name("body").and_then(|body| body.named_child(0));
        match first.filter(|first| first.kind() == "explicit_constructor_invocation") {
            Some(call) => {
                let target = call.child_by_field_name("constructor");
                if target.is_some_and(|target| target.kind() == "super") {
                    found.push((call, label(constructor)));
                }
            }
            None => found.push((constructor.child_by_field_name("name").unwrap_or(constructor), label(constructor))),
        }
    }
    found
}
