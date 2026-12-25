//! UNSAFE_HASH_EQUALS, as FindSecBugs 1.14.0 reports it, rebuilt from lab runs on SpotBugs 4.9.8. It is a name
//! based taint analysis, separate from the injection taint (`flow.rs`):
//! - Source: a local variable or parameter whose name contains `hash`, `md5`, `digest` or `sha` in any case (a name
//!   whose only `sha` is that of `shad`, `shap`, `shall`, `share` or `sharp` does not). Fields, method names and
//!   catch parameters never count, and neither does the result of `MessageDigest.digest`, `DigestUtils`, Guava
//!   `Hashing` or `hashCode()` by itself.
//! - Propagation: a store into a hash-named local taints it unless the value is constant-like; a store into any
//!   other local passes the taint on. The JDK calls `trim`, `toLowerCase`, `toUpperCase`, `substring`, `concat`,
//!   `intern`, `toString`, `String.valueOf`, `String.format` and the `StringBuilder` calls keep it; every other
//!   call drops it (`strip`, `repeat`, `new String(byte[])`, Base64, Hex), and so does a string `+`, which javac
//!   compiles to an `invokedynamic` call. A call of a method of the same file takes what its body returns for the
//!   arguments it is handed. The locals are followed without regard to the order of the statements.
//! - Sink: `String.equals(Object)` on a receiver whose static type is `String`, or `Arrays.equals(byte[], byte[])`,
//!   with either side tainted. `equalsIgnoreCase`, `contentEquals`, `compareTo`, `Objects.equals` and
//!   `MessageDigest.isEqual` never report.
//! - Unless `--spotbugs-exact`, a comparison with a published value is not reported (`public`).
//! - Report: priority 2 on the method, at the line of the call's `(`; findings of one line and operand collapse.
use super::calls::declaration;
use crate::java::helpers::arguments;
mod public;
use super::lines;
use super::sinks::{bodies, lambdas, places};
use crate::engine::source::{children, named_children};
use crate::java::flow::cfg::unwrap;
use crate::java::spotbugs::{Context, place};
use crate::java::types::expr::{Binding, Call};
use crate::java::types::model::Type;
use std::collections::HashSet;
use tree_sitter::Node;

pub const PATTERN: &str = "UNSAFE_HASH_EQUALS";

const MESSAGE: &str = "An attacker might be able to detect the value of the secret hash due to the exposure of comparison timing. When the functions Arrays.equals() or String.equals() are called, they will exit earlier if fewer bytes are matched.";
/// How deep the bodies of called methods are followed.
const DEEPEST: usize = 4;
/// `String` methods that give back a value as tainted as their receiver or arguments.
const STRING_KEEPS: &[&str] = &[
    "trim",
    "toLowerCase",
    "toUpperCase",
    "substring",
    "concat",
    "intern",
    "toString",
    "valueOf",
    "format",
];
const BUILDERS: &[&str] = &["java.lang.StringBuilder", "java.lang.StringBuffer"];
const BUILDER_KEEPS: &[&str] = &["append", "insert", "toString"];

/// Whether a local's name marks it as a hash.
fn hash_named(name: &str) -> bool {
    let mut lower = name.to_ascii_lowercase();
    for other in ["sharp", "share", "shall", "shad", "shap"] {
        lower = lower.replace(other, "");
    }
    ["hash", "md5", "digest", "sha"].iter().any(|part| lower.contains(part))
}

fn constant_like(context: &Context, node: Node) -> bool {
    let node = unwrap(node);
    match node.kind() {
        "null_literal" | "true" | "false" => true,
        kind if kind.ends_with("_literal") => true,
        "identifier" | "field_access" => context.resolver.constant_field_as(node, true),
        "binary_expression" => ["left", "right"].iter().all(|side| {
            node.child_by_field_name(side)
                .is_some_and(|side| constant_like(context, side))
        }),
        _ => false,
    }
}

/// A store into a local: its name and the values it takes.
struct Store<'a> {
    name: String,
    values: Vec<Node<'a>>,
}

struct Scan<'c, 'a> {
    context: &'c Context<'a>,
    tainted: HashSet<String>,
    caught: HashSet<String>,
    depth: usize,
}

/// The nodes of a body outside its lambdas and classes.
fn walk<'a>(body: Node<'a>) -> Vec<Node<'a>> {
    let mut found = Vec::new();
    let mut pending = vec![body];
    while let Some(node) = pending.pop() {
        if matches!(node.kind(), "class_body" | "lambda_expression") && node != body {
            continue;
        }
        found.push(node);
        pending.extend(children(node));
    }
    found
}

impl<'c, 'a> Scan<'c, 'a> {
    /// Works out which locals of a body are tainted. `handed` is what the caller hands each parameter, `seed` the
    /// locals a lambda captures.
    fn of(
        context: &'c Context<'a>,
        body: Node<'a>,
        parameters: Option<Node<'a>>,
        handed: Option<&[bool]>,
        seed: &HashSet<String>,
        depth: usize,
    ) -> (Self, Vec<Store<'a>>) {
        let mut scan = Scan {
            context,
            tainted: seed.clone(),
            caught: HashSet::new(),
            depth,
        };
        for (position, parameter) in parameters
            .map(children)
            .unwrap_or_default()
            .into_iter()
            .filter(|part| matches!(part.kind(), "formal_parameter" | "spread_parameter" | "identifier"))
            .enumerate()
        {
            let name = if parameter.kind() == "identifier" {
                Some(parameter)
            } else {
                crate::java::spotbugs::expose::parameter_name(parameter)
            };
            let Some(name) = name else { continue };
            let name = context.text(name).to_string();
            if hash_named(&name) || handed.is_some_and(|handed| handed.get(position).copied().unwrap_or(false)) {
                scan.tainted.insert(name);
            }
        }
        let mut stores = Vec::new();
        for node in walk(body) {
            match node.kind() {
                "catch_formal_parameter" => scan.caught.extend(
                    node.child_by_field_name("name")
                        .map(|name| context.text(name).to_string()),
                ),
                "variable_declarator" => {
                    if let (Some(name), Some(value)) =
                        (node.child_by_field_name("name"), node.child_by_field_name("value"))
                    {
                        stores.push(Store {
                            name: context.text(name).to_string(),
                            values: vec![value],
                        });
                    }
                }
                "enhanced_for_statement" => {
                    if let (Some(name), Some(value)) =
                        (node.child_by_field_name("name"), node.child_by_field_name("value"))
                    {
                        stores.push(Store {
                            name: context.text(name).to_string(),
                            values: vec![value],
                        });
                    }
                }
                "assignment_expression" => {
                    if let (Some(left), Some(right)) = (
                        node.child_by_field_name("left").map(unwrap),
                        node.child_by_field_name("right"),
                    ) {
                        if left.kind() == "identifier" {
                            stores.push(Store {
                                name: context.text(left).to_string(),
                                values: vec![right],
                            });
                        }
                    }
                }
                "method_invocation" => stores.extend(scan.appended(node)),
                _ => {}
            }
        }
        scan.settle(&stores);
        (scan, stores)
    }

    /// An `append` or `insert` on a builder held in a local: the local takes what is appended, also through a
    /// chain of such calls.
    fn appended(&self, node: Node<'a>) -> Option<Store<'a>> {
        let name = node.child_by_field_name("name").map(|name| self.context.text(name))?;
        if !matches!(name, "append" | "insert") {
            return None;
        }
        let mut values = arguments(node);
        let mut object = unwrap(node.child_by_field_name("object")?);
        while object.kind() == "method_invocation"
            && object
                .child_by_field_name("name")
                .is_some_and(|name| matches!(self.context.text(name), "append" | "insert"))
        {
            values.extend(arguments(object));
            object = unwrap(object.child_by_field_name("object")?);
        }
        (object.kind() == "identifier").then(|| Store {
            name: self.context.text(object).to_string(),
            values,
        })
    }

    fn settle(&mut self, stores: &[Store<'a>]) {
        loop {
            let before = self.tainted.len();
            for store in stores {
                if self.caught.contains(&store.name) || self.tainted.contains(&store.name) {
                    continue;
                }
                let named =
                    hash_named(&store.name) && store.values.iter().any(|value| !constant_like(self.context, *value));
                if named || store.values.iter().any(|value| self.taints(*value)) {
                    self.tainted.insert(store.name.clone());
                }
            }
            if self.tainted.len() == before {
                break;
            }
        }
    }

    fn local(&self, node: Node) -> bool {
        let name = self.context.text(node);
        matches!(self.context.resolver.binding(node, name), Some(Binding::Local(_))) && self.tainted.contains(name)
    }

    /// Whether an expression holds a tainted value.
    fn taints(&self, node: Node<'a>) -> bool {
        let node = unwrap(node);
        match node.kind() {
            "identifier" => self.local(node),
            "cast_expression" => node
                .child_by_field_name("value")
                .is_some_and(|value| self.taints(value)),
            "ternary_expression" => ["consequence", "alternative"]
                .iter()
                .filter_map(|arm| node.child_by_field_name(arm))
                .any(|arm| self.taints(arm)),
            "object_creation_expression" => {
                let builds = self
                    .context
                    .resolver
                    .resolve_constructor(node)
                    .is_some_and(|call| BUILDERS.contains(&call.declaring.as_str()));
                builds && arguments(node).into_iter().any(|argument| self.taints(argument))
            }
            "method_invocation" => self.call_taints(node),
            _ => false,
        }
    }

    fn call_taints(&self, node: Node<'a>) -> bool {
        let Some(call) = self.context.resolver.resolve_call(node) else {
            return false;
        };
        let given = arguments(node);
        let object = node.child_by_field_name("object");
        let receiver = object.is_some_and(|object| !call.method.is_static && self.taints(object));
        let any = given.iter().any(|argument| self.taints(*argument));
        let name = call.method.name.as_str();
        let on = call.receiver.erased().name();
        if call.declaring == "java.lang.String" && STRING_KEEPS.contains(&name) {
            return receiver || any;
        }
        if BUILDERS.contains(&on.as_str()) && BUILDER_KEEPS.contains(&name) {
            return receiver || any;
        }
        self.returned(&call, &given)
    }

    /// Whether the body of a method of the file gives back a tainted value for the arguments it is handed.
    fn returned(&self, call: &Call, given: &[Node<'a>]) -> bool {
        if self.depth >= DEEPEST || call.method.is_abstract {
            return false;
        }
        let context = self.context;
        let Some(class) = context.classes.get(&call.declaring) else {
            return false;
        };
        let Some(declaration) = declaration(context, *class, call) else {
            return false;
        };
        let (Some(body), parameters) = (
            declaration.child_by_field_name("body"),
            declaration.child_by_field_name("parameters"),
        ) else {
            return false;
        };
        let handed: Vec<bool> = given.iter().map(|argument| self.taints(*argument)).collect();
        let (inner, _) = Scan::of(
            context,
            body,
            parameters,
            Some(&handed),
            &HashSet::new(),
            self.depth + 1,
        );
        walk(body)
            .into_iter()
            .filter(|node| node.kind() == "return_statement")
            .any(|node| {
                named_children(node)
                    .into_iter()
                    .find(|part| !part.kind().ends_with("comment"))
                    .is_some_and(|value| inner.taints(value))
            })
    }

    /// The tainted operand of an `equals` call that is a sink: its text.
    fn sink(&self, node: Node<'a>) -> Option<String> {
        let call = self.context.resolver.resolve_call(node)?;
        let given = arguments(node);
        let string = |kind: &Type| kind.erased().name() == "java.lang.String";
        let operands: Vec<Node> = match call.method.name.as_str() {
            "equals"
                if call.method.parameters.len() == 1
                    && !call.method.is_static
                    && string(&call.receiver)
                    && node.child_by_field_name("object").is_some() =>
            {
                node.child_by_field_name("object").into_iter().chain(given).collect()
            }
            "equals"
                if call.declaring == "java.util.Arrays"
                    && call.method.parameters.len() == 2
                    && call
                        .method
                        .parameters
                        .iter()
                        .all(|kind| *kind == Type::Array(Box::new(Type::Primitive("byte")))) =>
            {
                given
            }
            _ => return None,
        };
        operands
            .into_iter()
            .find(|operand| self.taints(*operand))
            .map(|operand| self.context.text(unwrap(operand)).to_string())
    }
}

/// Reports the unsafe hash comparisons in the bodies and lambdas of the classes of a file.
pub fn hashes<'a>(context: &Context<'a>, declared: &[Node<'a>]) {
    if !context.wants(&[PATTERN]) {
        return;
    }
    for declaration in declared {
        let Some(own) = context.resolver.scope.names.get(&declaration.id()) else {
            continue;
        };
        for (body, parameters, _) in bodies(context, own, *declaration) {
            let seed = HashSet::new();
            if body.kind() != "lambda_expression" {
                let (scan, _) = Scan::of(context, body, parameters, None, &seed, 0);
                report(context, &scan, body);
                lambdas_of(context, &scan, body);
            } else {
                lambdas_of(
                    context,
                    &Scan {
                        context,
                        tainted: seed,
                        caught: HashSet::new(),
                        depth: 0,
                    },
                    body,
                );
            }
        }
    }
}

fn lambdas_of<'a>(context: &Context<'a>, outer: &Scan<'_, 'a>, body: Node<'a>) {
    for lambda in lambdas(body) {
        let (Some(inner), parameters) = (
            lambda.child_by_field_name("body"),
            lambda.child_by_field_name("parameters"),
        ) else {
            continue;
        };
        let (scan, _) = Scan::of(context, inner, parameters, None, &outer.tainted, 0);
        report(context, &scan, inner);
    }
}

fn report<'a>(context: &Context<'a>, scan: &Scan<'_, 'a>, body: Node<'a>) {
    let mut seen = HashSet::new();
    for node in walk(body).into_iter().filter(|node| node.kind() == "method_invocation") {
        let Some(operand) = scan.sink(node) else { continue };
        if crate::java::spotbugs::hardened() && public::compares_published(context, node) {
            continue;
        }
        let at = lines::line(context, node);
        if !seen.insert((at, operand)) {
            continue;
        }
        for label in places(context, node) {
            if let Some(finding) = context.finding_listed(
                PATTERN,
                node,
                at,
                MESSAGE.to_string(),
                place::function(&label),
                Vec::new(),
            ) {
                context.push(crate::engine::finding::Finding {
                    priority: Some(2),
                    ..finding
                });
            }
        }
    }
}
