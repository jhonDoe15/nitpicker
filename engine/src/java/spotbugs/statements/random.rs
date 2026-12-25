//! PREDICTABLE_RANDOM: a generator whose numbers can be guessed. SpotBugs reports every call that builds a
//! `java.util.Random`, including the constructor of a class that extends it, and every `ThreadLocalRandom.current()`
//! and `Math.random()`. It has no method label, so code in lambdas counts too. The engine reports only generators
//! whose numbers may become a secret (see `may_make_a_secret`), also through the methods of the run that use it and
//! whose result a caller in another file keeps as a secret (`Secrets`).
//! PREDICTABLE_RANDOM_SCALA is the same for `scala.util.Random` (lab on Java stubs of its Scaladoc surface): every
//! call that builds one, and every `next*` method called on its module, `Random$.MODULE$.nextInt()`. A method called
//! on another `scala.util.Random` and the static forwarders of the companion class are quiet.
use super::super::Context;
mod spread;
use crate::engine::finding::Finding;
use crate::engine::source::children;
use std::collections::HashSet;
use std::sync::Mutex;
use tree_sitter::Node;

/// A method of the run by class and name: overloads are not told apart.
type Method = (String, String);

/// Generators the hardened engine found no secret around in their own file, waiting for the whole run: one is
/// reported when a method that uses it returns a value a caller anywhere in the run keeps as a secret (`String
/// password = Letters.pick(12);`). One call deep: a caller that hands the value on to a method of a neutral name
/// is not followed further.
#[derive(Default)]
pub struct Secrets {
    waiting: Mutex<Vec<(Vec<Method>, Finding)>>,
    secret: Mutex<HashSet<Method>>,
}

impl Secrets {
    /// Takes the file's waiting findings and the methods of the run its secret-keeping calls name.
    pub fn note(&self, context: &Context, waiting: Vec<(Vec<Method>, Finding)>) {
        self.waiting
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .extend(waiting);
        let found = secret_calls(context);
        self.secret
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .extend(found);
    }

    pub fn settle(&self, out: &mut Vec<Finding>) {
        let waiting = std::mem::take(&mut *self.waiting.lock().unwrap_or_else(|poisoned| poisoned.into_inner()));
        let secret = self.secret.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        out.extend(
            waiting
                .into_iter()
                .filter(|(users, _)| users.iter().any(|user| secret.contains(user)))
                .map(|(_, finding)| finding),
        );
    }
}

/// The methods of the run that the file calls where the result may become a secret: the call sits around a secret
/// name, or the variable it is stored in is used around one.
fn secret_calls(context: &Context) -> Vec<Method> {
    let mut calls = Vec::new();
    crate::engine::source::walk(context.file.tree.root_node(), |part| {
        if part.kind() == "method_invocation" {
            calls.push(part);
        }
    });
    let mut kept: Option<HashSet<String>> = None;
    let mut found = Vec::new();
    for call in calls {
        let secret = around_a_secret(context, call)
            || stored_in(context, call)
                .is_some_and(|variable| kept.get_or_insert_with(|| secret_names(context)).contains(&variable));
        if !secret {
            continue;
        }
        let Some(resolved) = context.resolver.resolve_call(call) else {
            continue;
        };
        if context.resolver.index.from_source(&resolved.declaring) {
            found.push((resolved.declaring, resolved.method.name.clone()));
        }
    }
    found
}

/// The names of the file used around a secret.
fn secret_names(context: &Context) -> HashSet<String> {
    let mut names = HashSet::new();
    crate::engine::source::walk(context.file.tree.root_node(), |part| {
        if part.kind() == "identifier" && !names.contains(context.text(part)) && around_a_secret(context, part) {
            names.insert(context.text(part).to_string());
        }
    });
    names
}

/// The methods of the file that return a value and use the generator: the one that makes it, and those that use the
/// variable it is stored in.
fn users(context: &Context, node: Node) -> Vec<Method> {
    let method_of = |at: Node| {
        let method = crate::engine::source::ancestor(at, &["method_declaration"])?;
        if method
            .child_by_field_name("type")
            .is_none_or(|written| written.kind() == "void_type")
        {
            return None;
        }
        let class = crate::engine::source::ancestor(method, crate::java::types::scope::TYPE_DECLARATIONS)?;
        Some((
            context.resolver.scope.names.get(&class.id())?.clone(),
            context.text(method.child_by_field_name("name")?).to_string(),
        ))
    };
    let mut found: Vec<Method> = method_of(node).into_iter().collect();
    if let Some(variable) = stored_in(context, node) {
        crate::engine::source::walk(context.file.tree.root_node(), |part| {
            if part.kind() == "identifier" && context.text(part) == variable.as_str() {
                found.extend(method_of(part).filter(|method| !found.contains(method)));
            }
        });
    }
    found
}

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
        (
            SCALA_RULE,
            format!("This Scala random generator ({generator}) is predictable"),
        )
    } else {
        (
            "PREDICTABLE_RANDOM",
            format!("This random generator ({generator}) is predictable"),
        )
    };
    let place = super::super::place::function(label);
    let line = context.line(at);
    let same = |found: &crate::engine::finding::Finding| {
        found.rule == rule && found.line == line && found.symbol.as_deref() == Some(place.as_str())
    };
    if context
        .out
        .borrow()
        .iter()
        .any(|found| same(found) && found.message == message)
    {
        return;
    }
    context.report_listed(
        rule,
        at,
        context.line(at),
        message,
        place,
        2,
        vec![generator.to_string()],
    );
}

/// What a call or creation builds or hands out, when it is a predictable generator.
pub fn generator(context: &Context, node: Node) -> Option<&'static str> {
    let resolver = context.resolver;
    match node.kind() {
        "object_creation_expression" => {
            let made = node
                .child_by_field_name("type")
                .and_then(|written| resolver.type_node(written))?
                .name();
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
    "token",
    "tokens",
    "password",
    "passwords",
    "passwd",
    "pwd",
    "secret",
    "secrets",
    "salt",
    "nonce",
    "key",
    "keys",
    "session",
    "otp",
    "code",
    "codes",
    "csrf",
    "uuid",
    "id",
    "ids",
    "pin",
    "iv",
    "credential",
    "credentials",
    "auth",
    "captcha",
    "reset",
    "invite",
    "invitation",
    "sid",
    "jwt",
    "challenge",
    "activation",
    "verification",
    "signature",
    "apikey",
    "passcode",
];

/// Parts of a run-together lower-case name that still name a secret (`apikey`, `resetpassword`).
const SECRET_PARTS: &[&str] = &[
    "password", "passwd", "passcode", "secret", "token", "apikey", "nonce", "csrf",
];

const STATEMENTS: &[&str] = &[
    "expression_statement",
    "local_variable_declaration",
    "return_statement",
    "field_declaration",
    "if_statement",
    "for_statement",
    "while_statement",
    "constant_declaration",
];

/// The words of a name, split at `_`, at digits, before an upper-case letter that follows a lower-case one and before
/// the last capital of an acronym (`OTPCode` is `otp` and `code`); digits are dropped.
pub(crate) fn words(name: &str) -> Vec<String> {
    let letters: Vec<char> = name.chars().collect();
    let mut found = Vec::new();
    let mut word = String::new();
    for (at, letter) in letters.iter().enumerate() {
        let previous = at.checked_sub(1).map(|before| letters[before]);
        let next = letters.get(at + 1);
        let after_lower = previous.is_some_and(|before| before.is_ascii_lowercase());
        let acronym_end = previous.is_some_and(|before| before.is_ascii_uppercase())
            && next.is_some_and(|after| after.is_ascii_lowercase());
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
    words(name)
        .iter()
        .any(|word| SECRET_WORDS.contains(&word.as_str()) || SECRET_PARTS.iter().any(|part| word.contains(part)))
}

/// Whether the statement around the node, the method or constructor that holds it, or a class around it names a
/// secret.
fn around_a_secret(context: &Context, node: Node) -> bool {
    let statement = crate::engine::source::ancestor(node, STATEMENTS);
    let mut named = false;
    if let Some(statement) = statement {
        crate::engine::source::walk(statement, |part| {
            named |= part.kind() == "identifier" && names_a_secret(context.text(part))
        });
    }
    let named_secret = |declaration: Node| {
        declaration
            .child_by_field_name("name")
            .is_some_and(|name| names_a_secret(context.text(name)))
    };
    let mut at = crate::engine::source::parent(node);
    while let Some(place) = at {
        let declares = matches!(
            place.kind(),
            "method_declaration"
                | "constructor_declaration"
                | "class_declaration"
                | "record_declaration"
                | "enum_declaration"
        );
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
        let wraps = matches!(
            holder.kind(),
            "cast_expression" | "parenthesized_expression" | "binary_expression"
        ) || (holder.kind() == "method_invocation"
            && holder
                .child_by_field_name("object")
                .is_some_and(|object| object.id() == value.id()));
        if !wraps {
            break;
        }
        value = holder;
        holder = crate::engine::source::parent(holder)?;
    }
    let target = match holder.kind() {
        "variable_declarator" => holder.child_by_field_name("name"),
        "assignment_expression" => holder
            .child_by_field_name("left")
            .map(|left| left.child_by_field_name("field").unwrap_or(left)),
        _ => None,
    }?;
    Some(context.text(target).to_string())
}

/// A seed that asks for the same numbers on every run: a literal or a constant (`new Random(42)`, `new Random(SEED)`).
/// A clock or a value read at run time does not.
fn repeatable_seed(context: &Context, node: Node) -> bool {
    let Some(list) = node.child_by_field_name("arguments") else {
        return false;
    };
    let arguments: Vec<Node> = crate::engine::source::named_children(list)
        .into_iter()
        .filter(|part| !part.kind().ends_with("comment"))
        .collect();
    let [seed] = arguments.as_slice() else { return false };
    let mut seed = *seed;
    while matches!(
        seed.kind(),
        "parenthesized_expression" | "cast_expression" | "unary_expression"
    ) {
        let Some(inner) = seed
            .child_by_field_name("value")
            .or_else(|| seed.child_by_field_name("operand"))
            .or_else(|| seed.named_child(0))
        else {
            break;
        };
        seed = inner;
    }
    let constant = |name: &str| {
        name.len() > 1
            && name
                .chars()
                .all(|letter| letter.is_ascii_uppercase() || letter.is_ascii_digit() || letter == '_')
    };
    match seed.kind() {
        "decimal_integer_literal" | "hex_integer_literal" | "octal_integer_literal" | "binary_integer_literal" => true,
        "identifier" => constant(context.text(seed)),
        "field_access" => seed
            .child_by_field_name("field")
            .is_some_and(|field| constant(context.text(field))),
        _ => false,
    }
}

/// A generator whose numbers only pick a server or a sample is never reported (`spread`).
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
    let Some(variable) = stored_in(context, node) else {
        return false;
    };
    let mut used = false;
    crate::engine::source::walk(context.file.tree.root_node(), |part| {
        used |=
            part.kind() == "identifier" && context.text(part) == variable.as_str() && around_a_secret(context, part);
    });
    used
}

/// The Scala generator a call or creation builds or uses: `new scala.util.Random(..)`, or a `next*` method of the
/// module.
fn scala(context: &Context, node: Node) -> Option<String> {
    let resolver = context.resolver;
    match node.kind() {
        "object_creation_expression" => {
            let made = node
                .child_by_field_name("type")
                .and_then(|written| resolver.type_node(written))?
                .name();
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
    let Some(generator) = generator(context, node)
        .map(str::to_string)
        .or_else(|| scala(context, node))
    else {
        return;
    };
    if super::super::hardened() && spread::only_spreads_load(context, node) {
        return;
    }
    if super::super::hardened() && !may_make_a_secret(context, node) {
        let users = users(context, node);
        if users.is_empty() || children(node).iter().any(|part| part.kind() == "class_body") {
            return;
        }
        let message = format!("This random generator ({generator}) is predictable");
        let rule = if generator.starts_with(SCALA) {
            SCALA_RULE
        } else {
            "PREDICTABLE_RANDOM"
        };
        let message = if rule == SCALA_RULE {
            format!("This Scala random generator ({generator}) is predictable")
        } else {
            message
        };
        for label in super::super::place::methods(context, node) {
            let place = super::super::place::function(&label);
            if let Some(finding) = context.finding_listed(
                rule,
                node,
                context.line(node),
                message.clone(),
                place,
                vec![generator.clone()],
            ) {
                context.random.borrow_mut().push((
                    users.clone(),
                    Finding {
                        priority: Some(2),
                        ..finding
                    },
                ));
            }
        }
        return;
    }
    let generator = generator.as_str();
    let anonymous = children(node).iter().any(|part| part.kind() == "class_body");
    match context.resolver.scope.names.get(&node.id()).filter(|_| anonymous) {
        Some(own) => report_in(
            context,
            node,
            generator,
            &super::super::names::anonymous(context, own, node),
        ),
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
    let Some(extended) = class
        .child_by_field_name("superclass")
        .and_then(|written| written.named_child(0))
    else {
        return Vec::new();
    };
    if context
        .resolver
        .type_node(extended)
        .is_none_or(|kind| kind.name() != superclass)
    {
        return Vec::new();
    }
    let Some(body) = class.child_by_field_name("body") else {
        return Vec::new();
    };
    let Some(own) = context.resolver.scope.names.get(&class.id()) else {
        return Vec::new();
    };
    let label = |member: Node| super::member_label(context, own, class, member).unwrap_or_default();
    let constructors: Vec<Node> = children(body)
        .into_iter()
        .filter(|member| member.kind() == "constructor_declaration")
        .collect();
    let mut found = Vec::new();
    if constructors.is_empty() {
        let keyword = children(class)
            .into_iter()
            .find(|part| part.kind() == "class")
            .unwrap_or(class);
        found.push((keyword, label(class)));
    }
    for constructor in constructors {
        let first = constructor
            .child_by_field_name("body")
            .and_then(|body| body.named_child(0));
        match first.filter(|first| first.kind() == "explicit_constructor_invocation") {
            Some(call) => {
                let target = call.child_by_field_name("constructor");
                if target.is_some_and(|target| target.kind() == "super") {
                    found.push((call, label(constructor)));
                }
            }
            None => found.push((
                constructor.child_by_field_name("name").unwrap_or(constructor),
                label(constructor),
            )),
        }
    }
    found
}
