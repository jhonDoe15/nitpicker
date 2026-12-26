//! RV_RETURN_VALUE_IGNORED_BAD_PRACTICE, RV_RETURN_VALUE_IGNORED_NO_SIDE_EFFECT and BX_UNBOXING_IMMEDIATELY_REBOXED.
//! A call whose result the code drops (a call statement, the body of a lambda that returns nothing, a `for`
//! update) is reported once per method, called method and priority, on the first one's line, named after the
//! method javac gives the code. The bad-practice pattern takes the JDK methods of `jdk.rs` at priority 2 on a
//! receiver that is not an interface of the run. The no-side-effect pattern takes the JDK methods of `jdk.rs` and
//! the methods of the run that `effects.rs` and `settle.rs` find without side effects, at priority 2; priority 1
//! when the called method's result has the type of the method around (an assignable class, the same primitive but
//! `boolean`, the same array). Both take one more when an exception handler covers code all on the call's line,
//! and priority 3 is not reported. `void` methods, `equals(Object)`, methods marked to have their result ignored,
//! and overrides of a JDK method of the bad-practice pattern are not reported. A method of the run is named without
//! its package when it is in the caller's package; the SARIF place of a JDK method drops a `java.lang.` prefix.
//! SpotBugs 4.9 throws on a dropped `clone()` of an array (it looks the array class up as a package) and gives up
//! these patterns for the rest of the class: the methods javac writes after it, and the code of its own method
//! after the call, report nothing, while the ones before it do (SpotBugs only flushes the crashed method's earlier
//! findings when it goes on to another class, which a nested class or a later file of a run does).
mod boxes;
mod checked;
mod effects;
pub(in crate::java::spotbugs) mod jdk;
mod settle;

pub use {
    effects::{Key, key_of, selfish_summaries, summaries},
    jdk::quiet as jdk_quiet,
    settle::{Effects, Wait},
};

use super::{Context, names};
use crate::engine::finding::Finding;
use crate::engine::nodes::sitter::code_children;
use crate::engine::source::{children, parent};
use crate::java::types::expr::Call;
use crate::java::types::model::Type;
use std::collections::HashSet;
use tree_sitter::Node;

pub const BAD_PRACTICE: &str = "RV_RETURN_VALUE_IGNORED_BAD_PRACTICE";
pub const NO_SIDE_EFFECT: &str = "RV_RETURN_VALUE_IGNORED_NO_SIDE_EFFECT";
/// Where javac writes the method around a dropped call in its class: declared methods and constructors in source
/// order (instance initializers run inside the first constructor, a default one comes first), then the bodies of
/// lambdas, then the static initializer. The class body it belongs to tells the classes apart.
fn written_at(node: Node) -> Option<(usize, (u8, usize, usize))> {
    let mut lambda = false;
    let mut at = node;
    while let Some(up) = parent(at) {
        match up.kind() {
            "lambda_expression" => lambda = true,
            "class_body" => {
                let position = at.start_byte();
                let order = match at.kind() {
                    _ if lambda => (1, position, node.start_byte()),
                    "method_declaration" | "constructor_declaration" | "compact_constructor_declaration" => {
                        (0, position, node.start_byte())
                    }
                    "static_initializer" => (2, position, node.start_byte()),
                    _ => (
                        0,
                        children(up)
                            .iter()
                            .find(|member| member.kind() == "constructor_declaration")
                            .map_or(0, Node::start_byte),
                        node.start_byte(),
                    ),
                };
                return Some((up.id(), order));
            }
            _ => {}
        }
        at = up;
    }
    None
}

/// Whether the dropped call is `clone()` on an array, which javac compiles as a call on the array class itself.
fn array_clone(context: &Context, dropped: &Dropped) -> bool {
    dropped.call.method.name == "clone"
        && dropped
            .node
            .child_by_field_name("object")
            .and_then(|object| context.resolver.type_of(object))
            .is_some_and(|kind| matches!(kind, Type::Array(_)))
}

const BOUNDARIES: &[&str] = &[
    "lambda_expression",
    "class_body",
    "method_declaration",
    "constructor_declaration",
];

/// Whether an exception handler covers a node with a range of code all on the node's line, which SpotBugs takes as
/// a call made for its exceptions: the body of a `try` with a `catch` or a `finally` with code, a `catch` block of a
/// `try` with such a `finally`, the resources and body of a try-with-resources, a `synchronized` block or the body
/// of a method Lombok's `@Synchronized` wraps in one.
pub fn covered(context: &Context, node: Node) -> bool {
    let mut inner = node;
    let mut at = parent(node);
    let filled = |part: &Node| {
        part.kind() == "finally_clause"
            && part.named_child(0).is_some_and(|block| {
                children(block)
                    .iter()
                    .any(|code| code.is_named() && !code.kind().ends_with("comment"))
            })
    };
    while let Some(holder) = at {
        let locked = holder.kind() == "method_declaration" && super::lombok::annotated(context, holder, "Synchronized");
        if BOUNDARIES.contains(&holder.kind()) && !locked {
            return false;
        }
        let parts = children(holder);
        let finally = parts.iter().any(filled);
        let caught = parts.iter().any(|part| part.kind() == "catch_clause");
        let body = holder
            .child_by_field_name("body")
            .filter(|body| body.id() == inner.id());
        let range = match holder.kind() {
            "try_statement" if caught || finally => body.map(|body| (body, body)),
            "try_with_resources_statement" => holder
                .child_by_field_name("resources")
                .zip(holder.child_by_field_name("body"))
                .filter(|_| body.is_some() || inner.kind() == "resource_specification"),
            "catch_clause" if parent(holder).is_some_and(|tried| children(tried).iter().any(filled)) => {
                holder.child_by_field_name("body").map(|body| (body, body))
            }
            "synchronized_statement" => body.map(|body| (body, body)),
            "method_declaration" => match body {
                Some(body) => Some((body, body)),
                None => return false,
            },
            _ => None,
        };
        if let Some((first, last)) = range {
            let start = if first.kind() == "resource_specification" {
                Some(first)
            } else {
                code_children(first).first().copied()
            };
            let end = code_children(last).last().copied().or(start);
            let line = context.line(node);
            return start.is_some_and(|start| context.line(start) == line)
                && end.is_some_and(|end| context.line_at(end.end_byte().saturating_sub(1)) == line);
        }
        inner = holder;
        at = parent(holder);
    }
    false
}

const STATEMENT_HOLDERS: [&str; 10] = [
    "block",
    "constructor_body",
    "switch_block_statement_group",
    "labeled_statement",
    "if_statement",
    "while_statement",
    "do_statement",
    "for_statement",
    "enhanced_for_statement",
    "expression_statement",
];

/// Whether a `switch` rule belongs to a switch expression whose value is used: its parent is not a statement, or is
/// the body of a rule of another such switch (`default -> switch (y) { ... };`), whose arms then yield values too.
fn yields_value(arm: Node) -> bool {
    let Some(switch) = crate::engine::source::ancestor(arm, &["switch_expression", "switch_statement"])
        .filter(|switch| switch.kind() == "switch_expression")
    else {
        return false;
    };
    match parent(switch) {
        Some(used) if used.kind() == "expression_statement" => {
            parent(used).is_some_and(|outer| outer.kind() == "switch_rule" && yields_value(outer))
        }
        Some(used) => !STATEMENT_HOLDERS.contains(&used.kind()),
        None => true,
    }
}

/// Whether the code drops the value of a call or `new` expression.
fn dropped(context: &Context, node: Node) -> bool {
    let Some(holder) = parent(node) else { return false };
    match holder.kind() {
        "expression_statement" => !parent(holder).is_some_and(|arm| arm.kind() == "switch_rule" && yields_value(arm)),
        "field_access" | "method_invocation"
            if holder
                .child_by_field_name("object")
                .is_some_and(|object| object.id() == node.id()) =>
        {
            static_member(context, holder)
        }
        "for_statement" => ["update", "init"].iter().any(|field| {
            holder
                .children_by_field_name(field, &mut holder.walk())
                .any(|part| part.id() == node.id())
        }),
        "lambda_expression" => {
            holder
                .child_by_field_name("body")
                .is_some_and(|body| body.id() == node.id())
                && context
                    .resolver
                    .lambda_target(holder)
                    .and_then(|target| context.resolver.function_type(&target))
                    .is_some_and(|(_, returned)| returned == Type::Primitive("void"))
        }
        _ => false,
    }
}

/// Whether a field read or call is static, so javac drops the value of the expression written before it.
fn static_member(context: &Context, holder: Node) -> bool {
    use crate::java::types::model::flag;
    if holder.kind() == "method_invocation" {
        return context
            .resolver
            .resolve_call(holder)
            .is_some_and(|call| call.method.is_static);
    }
    let Some(name) = holder.child_by_field_name("field") else {
        return false;
    };
    let Some(Type::Class(class, _)) = holder
        .child_by_field_name("object")
        .and_then(|object| context.resolver.type_of(object))
        .map(|kind| kind.erased())
    else {
        return false;
    };
    context
        .resolver
        .index
        .field(&class, context.text(name))
        .is_some_and(|(_, field)| field.flags & flag::STATIC != 0)
}

/// The class the compiled call is made on: the type of the receiver, `Object` for its methods on an interface.
pub(super) fn made_on(context: &Context, call: &Call) -> String {
    let receiver = match &call.receiver {
        Type::Class(name, _) => name.split('&').next().unwrap_or(name).to_string(),
        _ => call.declaring.clone(),
    };
    let interface = context
        .resolver
        .index
        .get(&receiver)
        .is_some_and(|info| info.is_interface);
    if call.method.is_static || call.method.name == "<init>" || (interface && call.declaring == "java.lang.Object") {
        return call.declaring.clone();
    }
    receiver
}

/// A class as a message names it from code of `from`: nothing for the same class, without the package for the
/// same package or `java.lang`.
pub(super) fn relative(from: &str, class: &str) -> String {
    let package = names::package_of(class);
    if from == class {
        String::new()
    } else if package == names::package_of(from) || package == "java.lang" {
        format!("{}.", names::short(class))
    } else {
        format!("{class}.")
    }
}

fn shown_parameters(context: &Context, call: &Call) -> String {
    call.method
        .parameters
        .iter()
        .map(|kind| names::simple(context, kind))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The called method as SpotBugs names it: in full, and as the message shows it from the caller.
fn named(context: &Context, call: &Call, class: &str, caller: &str, node: Node) -> (String, String) {
    let mut listed = shown_parameters(context, call);
    let binary = names::binary(context, class);
    if call.method.name == "<init>" {
        let full = if children(node).iter().any(|part| part.kind() == "class_body") {
            Some(names::anonymous(context, class, node))
        } else {
            local_constructor(context, call, class)
        };
        if let Some(inside) = full
            .as_deref()
            .and_then(|full| full.split_once('('))
            .and_then(|(_, rest)| rest.strip_suffix(')'))
        {
            listed = inside.to_string();
        }
        let member = !class
            .split('.')
            .any(|part| part.starts_with(|first: char| first.is_ascii_digit()));
        if let Some((outer, _)) = class
            .rsplit_once('.')
            .filter(|_| member && crate::java::javac::inner_class(context.resolver, class))
        {
            let outer = names::simple(context, &Type::class(outer));
            listed = if listed.is_empty() {
                outer
            } else {
                format!("{outer}, {listed}")
            };
        }
        let package = names::package_of(&binary);
        let near = package == names::package_of(caller) || package == "java.lang";
        let shown = if near { names::short(&binary) } else { binary.as_str() };
        return (format!("new {binary}({listed})"), format!("new {shown}({listed})"));
    }
    let full = format!("{binary}.{}({listed})", call.method.name);
    (
        full,
        format!("{}{}({listed})", relative(caller, &binary), call.method.name),
    )
}

/// The constructor of a local class of the file as the compiler writes it: the instance around it, the declared
/// parameters, then the variables the class takes from the method.
fn local_constructor(context: &Context, call: &Call, class: &str) -> Option<String> {
    let declaration = *context.classes.get(class)?;
    let in_constructor = parent(declaration).is_some_and(|holder| holder.kind() == "constructor_body");
    if !crate::java::javac::declared_locally(declaration) && !in_constructor {
        return None;
    }
    let body = declaration.child_by_field_name("body")?;
    let parameters = jdk::parameters(&call.method.parameters);
    let constructor = super::place::members(body)
        .into_iter()
        .filter(|member| member.kind() == "constructor_declaration")
        .find(|member| {
            let (erased, _, _) = context.resolver.parameters(member.child_by_field_name("parameters"));
            jdk::parameters(&erased) == parameters
        });
    let outer = crate::java::javac::instance_around(context.resolver, declaration);
    Some(names::method(
        context,
        class,
        constructor.unwrap_or(declaration),
        outer.as_deref(),
    ))
}

/// A call whose result is dropped, with what SpotBugs needs to judge it.
pub struct Dropped<'a> {
    pub node: Node<'a>,
    pub call: Call,
    pub labels: Vec<String>,
    pub line: usize,
}

pub(super) fn call_of(context: &Context, node: Node) -> Option<Call> {
    match node.kind() {
        "method_invocation" => context.resolver.resolve_call(node),
        "object_creation_expression" => {
            let anonymous = children(node).iter().any(|part| part.kind() == "class_body");
            let mut call = if anonymous {
                let own = context.resolver.scope.names.get(&node.id())?.clone();
                let mut call = context
                    .resolver
                    .resolve_constructor(node)
                    .or_else(|| context.resolver.resolve_call(node))?;
                call.declaring.clone_from(&own);
                call.receiver = Type::class(&own);
                call.method.parameters = Vec::new();
                call.method.is_static = false;
                call
            } else {
                context.resolver.resolve_constructor(node)?
            };
            call.method.name = "<init>".to_string();
            Some(call)
        }
        _ => None,
    }
}

pub(super) fn dropped_calls<'a>(context: &Context<'a>) -> Vec<Dropped<'a>> {
    let mut found = Vec::new();
    crate::engine::source::walk(context.file.tree.root_node(), |node| {
        if !matches!(node.kind(), "method_invocation" | "object_creation_expression") || !dropped(context, node) {
            return;
        }
        let Some(call) = call_of(context, node) else { return };
        let labels = super::place::methods(context, node);
        let line = match node.child_by_field_name("arguments") {
            Some(arguments) if node.kind() == "method_invocation" => context.line(arguments),
            _ => context.line(node),
        };
        found.push(Dropped {
            node,
            call,
            labels,
            line,
        });
    });
    found
}

/// Whether the result of the called method has the type of the method around the call, which SpotBugs takes as a
/// lost return value.
fn lost_return(context: &Context, node: Node, call: &Call) -> bool {
    let Some(around) = context.resolver.returned_type(node).map(|kind| kind.erased()) else {
        return false;
    };
    let returned = if call.method.name == "<init>" {
        Type::class(&call.declaring)
    } else {
        call.method.returns.erased()
    };
    match (&returned, &around) {
        (Type::Primitive(one), Type::Primitive(two)) => one == two && *one != "boolean",
        (Type::Class(one, _), Type::Class(two, _)) => context.resolver.index.is_subtype(one, two),
        (Type::Array(_), Type::Array(_)) => returned == around,
        _ => false,
    }
}

/// A call whose result SpotBugs never takes as lost: a `void` method, `equals(Object)`, an override of a JDK method whose result
/// should be checked (SpotBugs takes it as such at priority 3), or one marked, or in a class marked, with
/// `@CanIgnoreReturnValue`.
fn ignorable(context: &Context, call: &Call) -> bool {
    let marked = |flags: u32| flags & crate::java::types::model::flag::IGNORE_RESULT != 0;
    let void = call.method.name != "<init>" && call.method.returns == Type::Primitive("void");
    let index = context.resolver.index;
    let parameters = jdk::parameters(&call.method.parameters);
    let overrides_checked = index.from_source(&call.declaring)
        && index
            .lineage(&call.declaring)
            .iter()
            .filter(|above| !index.from_source(above))
            .any(|above| jdk::known(above, &call.method.name, &parameters).is_some_and(|known| known.checked));
    let equals = call.method.name == "equals" && parameters == "java.lang.Object";
    void || equals
        || overrides_checked
        || marked(call.method.flags)
        || context
            .resolver
            .index
            .get(&call.declaring)
            .is_some_and(|info| marked(info.flags))
}

/// Whether the call packs a primitive into its varargs array (`Objects.hash(count)`), which javac boxes with a
/// `valueOf` call: SpotBugs does not report such a dropped call as having no side effect.
fn boxes_into_varargs(context: &Context, node: Node, call: &Call) -> bool {
    let Some(arguments) = node.child_by_field_name("arguments") else {
        return false;
    };
    if !call.method.varargs {
        return false;
    }
    let fixed = call.method.parameters.len().saturating_sub(1);
    let mut cursor = arguments.walk();
    arguments
        .named_children(&mut cursor)
        .skip(fixed)
        .any(|argument| matches!(context.resolver.type_of(argument), Some(Type::Primitive(kind)) if kind != "void"))
}

/// The file's dropped results: bad-practice findings at once, the rest for `Effects` to settle with the whole run.
pub fn returns(context: &Context, effects: &Effects) {
    if context.wants(&[boxes::PATTERN]) {
        boxes::boxes(context);
    }
    let is_bad_wanted = context.wants(&[BAD_PRACTICE]);
    let is_side_wanted = context.wants(&[NO_SIDE_EFFECT]);
    if is_side_wanted || context.wants(checked::PATTERNS) {
        effects.refer(settle::referenced(context));
    }
    if is_side_wanted {
        effects.note(effects::summaries(context, false));
    }
    if !is_bad_wanted && !is_side_wanted && !context.wants(checked::PATTERNS) {
        return;
    }
    let all = reached(context, dropped_calls(context));
    let mut reporter = Reporter {
        context,
        seen: HashSet::new(),
        waiting: Vec::new(),
    };
    checked::checked(context, &all, &mut reporter.waiting);
    for dropped in all.iter().filter(|_| is_bad_wanted || is_side_wanted) {
        let callee = Callee::of(context, dropped);
        for label in &dropped.labels {
            if is_bad_wanted {
                reporter.bad_practice(dropped, &callee, label);
            }
            if is_side_wanted {
                reporter.no_side_effect(dropped, &callee, label);
            }
        }
    }
    effects.wait(reporter.waiting);
}

/// The dropped calls of each class up to the first clone of an array, at which SpotBugs gives the class up.
fn reached<'a>(context: &Context<'a>, all: Vec<Dropped<'a>>) -> Vec<Dropped<'a>> {
    let mut crashes: std::collections::HashMap<usize, (u8, usize, usize)> = std::collections::HashMap::new();
    for dropped in all.iter().filter(|dropped| array_clone(context, dropped)) {
        if let Some((class, order)) = written_at(dropped.node) {
            let first = crashes.entry(class).or_insert(order);
            *first = (*first).min(order);
        }
    }
    let is_reached = |dropped: &Dropped| {
        let Some((class, order)) = written_at(dropped.node) else {
            return true;
        };
        crashes.get(&class).is_none_or(|crash| order <= *crash)
    };
    all.into_iter().filter(is_reached).collect()
}

/// The method a dropped call calls, as SpotBugs sees it.
struct Callee {
    known: Option<jdk::Known>,
    /// The class SpotBugs looks the method up in.
    lookup: String,
    /// The method with its full class name, and as the message shows it.
    full: String,
    shown: String,
    is_covered: bool,
    is_through_interface: bool,
}

impl Callee {
    fn of(context: &Context, dropped: &Dropped) -> Callee {
        let (call, index) = (&dropped.call, context.resolver.index);
        let on = made_on(context, call);
        let is_own = index.from_source(&on);
        let lookup = if is_own { call.declaring.clone() } else { on };
        let known = if call.declaring == "java.lang.Object" && call.method.name == "<init>" {
            Some(jdk::Known {
                ignored: true,
                pure: true,
                ..jdk::Known::default()
            })
        } else if index.from_source(&call.declaring) {
            None
        } else {
            jdk::known(&lookup, &call.method.name, &jdk::parameters(&call.method.parameters))
        };
        let caller = crate::java::types::scope::enclosing_types(context.resolver.scope, dropped.node)
            .first()
            .map_or_default(|own| names::binary(context, own));
        let class = match &known {
            Some(known) => known.named.unwrap_or(&lookup),
            None => &call.declaring,
        };
        let (full, shown) = named(context, call, class, &caller, dropped.node);
        let declaring = index.get(&call.declaring);
        Callee {
            known,
            full,
            shown,
            is_covered: covered(context, dropped.node),
            is_through_interface: is_own && declaring.is_some_and(|info| info.is_interface),
            lookup,
        }
    }
}

struct Reporter<'r, 'a> {
    context: &'r Context<'a>,
    seen: HashSet<(&'static str, String, String, u8)>,
    /// Findings that only hold once other files have been read.
    waiting: Vec<(settle::Wait, Finding)>,
}

impl Reporter<'_, '_> {
    fn is_new(&mut self, pattern: &'static str, (label, full): (&str, &str), priority: u8) -> bool {
        self.seen
            .insert((pattern, label.to_string(), full.to_string(), priority))
    }

    fn bad_practice(&mut self, dropped: &Dropped, callee: &Callee, label: &str) {
        let full = &callee.full;
        let is_checked = callee.known.is_some_and(|known| known.checked);
        if callee.is_covered || callee.is_through_interface || !is_checked {
            return;
        }
        if self.is_new(BAD_PRACTICE, (label, full), 2) {
            let package = &self.context.resolver.scope.package;
            let message = format!("Exceptional return value of {full} ignored in {label}");
            let place = format!("function:{full}|{package}@{full}");
            let listed = vec![full.clone(), label.to_string()];
            self.context
                .report_listed(BAD_PRACTICE, dropped.node, dropped.line, message, place, 2, listed);
        }
    }

    fn no_side_effect(&mut self, dropped: &Dropped, callee: &Callee, label: &str) {
        let (context, call) = (self.context, &dropped.call);
        if ignorable(context, call) || boxes_into_varargs(context, dropped.node, call) || checked::takes(context, call)
        {
            return;
        }
        let is_lost = lost_return(context, dropped.node, call);
        let priority = if is_lost { 1 } else { 2 } + u8::from(callee.is_covered);
        if priority > 2 || !self.is_new(NO_SIDE_EFFECT, (label, &callee.full), priority) {
            return;
        }
        let Some(finding) = pure_call(context, dropped, callee).map(|finding| Finding {
            priority: Some(priority),
            ..finding
        }) else {
            return;
        };
        match &callee.known {
            Some(known) if known.ignored => match known.named {
                Some(named) if named != callee.lookup => {
                    self.waiting
                        .push((settle::Wait::Referenced(named.to_string()), finding));
                }
                _ => context.push(finding),
            },
            None if context.resolver.index.from_source(&call.declaring) => {
                self.waiting.push((settle::Wait::Run(effects::key_of(call)), finding));
            }
            _ => {}
        }
    }
}

/// The finding for a dropped result of a call without a side effect.
fn pure_call(context: &Context, dropped: &Dropped, callee: &Callee) -> Option<Finding> {
    let shown = &callee.shown;
    let listed = if callee.known.is_some() { shown } else { &callee.full };
    let place = format!(
        "function:{}|{}@{shown}",
        listed.strip_prefix("java.lang.").unwrap_or(listed),
        context.resolver.scope.package
    );
    context.finding_listed(
        NO_SIDE_EFFECT,
        dropped.node,
        dropped.line,
        format!("Return value of {shown} ignored, but method has no side effect"),
        place,
        vec![shown.clone()],
    )
}
