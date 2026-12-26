//! SpotBugs' null-pointer patterns that need the flow of values through a method, rebuilt on the engine's flow
//! graph from the documented meaning of each pattern and from what SpotBugs 4.9.8 reports on test code:
//! NP_NULL_ON_SOME_PATH_FROM_RETURN_VALUE, NP_NULL_ON_SOME_PATH and NP_ALWAYS_NULL.
//!
//! What the experiments show, and what this follows:
//! - A value may be null when it comes from a method or a field marked `@CheckForNull` (or with a nickname for it),
//!   from `null`, or from the null side of a test.
//! - Such a value is reported where it is dereferenced. A value that only may be null is not reported once the
//!   flow has split, unless it is dereferenced whichever way the flow goes; a `return` and a `throw` (which
//!   dereferences only what it throws) count as ways that do not dereference, exceptions thrown by calls do not
//!   count as ways at all, and nothing that may be null crosses into an exception handler.
//! - A method of the same file that dereferences a parameter whichever way it goes dereferences what it is handed.
//!   The array of a method with a variable number of parameters and calls more than twelve deep are not followed.
//! - A test of the value (`== null`, `!= null`, `Objects.isNull`, `Objects.nonNull`, `instanceof`) and
//!   `Objects.requireNonNull` end the report. A comparison with `null` that is only turned into a boolean is not
//!   a test, and neither is a test of a `volatile` field.
//! - The test of an `assert` is run: a dereference in it is reported. Past any `assert`, nothing is reported for
//!   a value that only may be null before it, and what the assertion compares with `null` is not null after it.
//! - Results of one method dereferenced on one line make one finding.
//! - What is known about a field that some code stores into after construction ends at the calls and blocks
//!   `forget` lists; the field then holds a value nothing is known about. A `volatile` field is read anew each time.
//! - In a lambda body only the redundant tests and reads of known nulls are reported; an anonymous class inside one
//!   is looked at as any class.
//! - A `switch` statement of the old form without `default`: the way past every case counts as not taken.
mod chain;
mod checked;
mod copies;
mod effects;
pub(super) mod elsewhere;
mod ends;
mod forget;
mod forward;
mod given;
mod handed;
mod jdk;
mod marks;
mod must;
mod paths;
mod priority;
pub(super) mod redundant;
mod ways;

use super::{Context, names};
use crate::engine::source::{children, parent};
use crate::java::helpers::{body_children, has_modifier};
use effects::{How, Mode, Shared, Unit};
pub use elsewhere::Elsewhere;
use forward::{Flow, Kind, NULL, Origin, Site};
use paths::strip;
use std::collections::{BTreeMap, HashMap, HashSet};
use tree_sitter::Node;

const FROM_RETURN: &str = "NP_NULL_ON_SOME_PATH_FROM_RETURN_VALUE";
const SOME_PATH: &str = "NP_NULL_ON_SOME_PATH";
const EXCEPTION_PATH: &str = "NP_NULL_ON_SOME_PATH_EXCEPTION";
const ALWAYS: &str = "NP_ALWAYS_NULL";
const PARAMETER: &str = "NP_NULL_PARAM_DEREF";
const NONVIRTUAL: &str = "NP_NULL_PARAM_DEREF_NONVIRTUAL";
const ALL_TARGETS: &str = "NP_NULL_PARAM_DEREF_ALL_TARGETS_DANGEROUS";

struct Initializer {
    fixed: bool,
    /// `(key, volatile, of_this)` when this unit is a field declarator initializer.
    assigned: Option<(String, bool, bool)>,
}

struct MemberUnit<'a> {
    body: Node<'a>,
    parameters: Option<Node<'a>>,
    label: String,
    initializer: Option<Initializer>,
}

struct Labels<'c, 'a> {
    context: &'c Context<'a>,
    own: &'c str,
    class: Node<'a>,
}

impl<'a> Labels<'_, 'a> {
    fn outer(&self) -> Option<String> {
        let inner = self.class.kind() == "class_declaration"
            && !has_modifier(self.class, "static")
            && parent(self.class).is_some_and(|holder| holder.kind() == "class_body");
        let nest = crate::java::types::scope::enclosing_types(self.context.resolver.scope, self.class);
        nest.get(1).filter(|_| inner).cloned()
    }

    fn fixed(&self) -> String {
        let owner = names::binary(self.context, self.own);
        let simple = owner.rsplit(['.', '$']).next().unwrap_or_default().to_string();
        format!("{owner}.<static initializer for {simple}>()")
    }

    fn constructor(&self) -> String {
        let outer = self.outer();
        let first = body_children(self.class)
            .into_iter()
            .find(|member| member.kind() == "constructor_declaration");
        match first {
            Some(first) => names::method(self.context, self.own, first, outer.as_deref()),
            None if self.class.kind() == "object_creation_expression" => {
                format!("new {}()", names::binary(self.context, self.own))
            }
            None => names::method(self.context, self.own, self.class, outer.as_deref()),
        }
    }

    /// The bodies a member holds, each with its parameters and the name messages give it.
    fn units(&self, member: Node<'a>) -> Vec<MemberUnit<'a>> {
        let body = member.child_by_field_name("body");
        let parameters = member.child_by_field_name("parameters");
        match member.kind() {
            "method_declaration" => body
                .map(|body| MemberUnit {
                    body,
                    parameters,
                    label: names::method(self.context, self.own, member, None),
                    initializer: None,
                })
                .into_iter()
                .collect(),
            "constructor_declaration" => {
                let label = names::method(self.context, self.own, member, self.outer().as_deref());
                body.map(|body| MemberUnit {
                    body,
                    parameters,
                    label,
                    initializer: None,
                })
                .into_iter()
                .collect()
            }
            "compact_constructor_declaration" => {
                let label = names::method(self.context, self.own, self.class, None);
                body.map(|body| MemberUnit {
                    body,
                    parameters: self.class.child_by_field_name("parameters"),
                    label,
                    initializer: None,
                })
                .into_iter()
                .collect()
            }
            "static_initializer" => children(member)
                .into_iter()
                .find(|part| part.kind() == "block")
                .map(|block| MemberUnit {
                    body: block,
                    parameters: None,
                    label: self.fixed(),
                    initializer: Some(Initializer {
                        fixed: true,
                        assigned: None,
                    }),
                })
                .into_iter()
                .collect(),
            // The arguments of an enum constant are worked out in the static initializer.
            "enum_constant" if member.child_by_field_name("arguments").is_some() => vec![MemberUnit {
                body: member,
                parameters: None,
                label: self.fixed(),
                initializer: Some(Initializer {
                    fixed: true,
                    assigned: None,
                }),
            }],
            "block" => vec![MemberUnit {
                body: member,
                parameters: None,
                label: self.constructor(),
                initializer: Some(Initializer {
                    fixed: false,
                    assigned: None,
                }),
            }],
            "field_declaration" | "constant_declaration" => {
                let fixed = member.kind() == "constant_declaration"
                    || has_modifier(member, "static")
                    || self.class.kind() == "interface_declaration";
                let volatile = has_modifier(member, "volatile");
                let is_final = member.kind() == "constant_declaration"
                    || has_modifier(member, "final")
                    || self.class.kind() == "interface_declaration";
                let label = if fixed { self.fixed() } else { self.constructor() };
                children(member)
                    .into_iter()
                    .filter(|part| part.kind() == "variable_declarator")
                    .filter_map(|part| {
                        let value = part.child_by_field_name("value")?;
                        let assigned = part.child_by_field_name("name").map(|name| {
                            let name = self.context.text(name);
                            let key = if fixed {
                                format!("{}.{name}", self.own)
                            } else {
                                format!("this.{name}")
                            };
                            (key, volatile, !fixed && !is_final)
                        });
                        Some(MemberUnit {
                            body: value,
                            parameters: None,
                            label: label.clone(),
                            initializer: Some(Initializer { fixed, assigned }),
                        })
                    })
                    .collect()
            }
            _ => Vec::new(),
        }
    }
}

fn line(context: &Context, site: &Site) -> usize {
    let of = strip(site.of);
    match site.how {
        How::Parameter if site.at.kind() == "object_creation_expression" => {
            super::compare::lines::line(context, site.at)
        }
        How::Call | How::Parameter | How::Return => context.line(site.at),
        How::Other if of.kind() == "method_invocation" => context.line(of.child_by_field_name("name").unwrap_or(of)),
        How::Other => context.line_at(of.end_byte().saturating_sub(1)),
    }
}

fn report<'a>(shared: &Shared<'_, 'a>, unit: &Unit<'_, 'a>, flow: &Flow<'_, '_, 'a>, label: &str) {
    let mut grouped: BTreeMap<u32, Vec<&Site>> = BTreeMap::new();
    for site in &flow.sites {
        grouped.entry(site.origin).or_default().push(site);
    }
    let mut reporter = Reporter {
        context: shared.context,
        unit,
        flow,
        label,
        checks: std::cell::OnceCell::new(),
        returned: std::collections::HashSet::new(),
        dereferenced: std::collections::HashSet::new(),
    };
    for (origin, mut sites) in grouped {
        let origin = &flow.origins[origin as usize];
        // Only a result marked as possibly null is reported where a method marked never null returns it; any other
        // value returned there is NP_NONNULL_RETURN_VIOLATION.
        if origin.kind != Kind::Returned {
            sites.retain(|site| site.how != How::Return);
        }
        sites.sort_by_key(|site| site.at.start_byte());
        sites.dedup_by_key(|site| site.at.id());
        // SpotBugs reports nothing for a dereference a `catch` of `NullPointerException` itself would see.
        let Some(first) = sites.first().filter(|first| !priority::swallowed(unit, first.at)) else {
            continue;
        };
        // Nor for one past which the method can neither return nor throw.
        let is_last = first.tag != NULL && ends::past(unit, first.at) == ends::Ends::Never;
        if origin.kind == Kind::Returned {
            if !is_last {
                reporter.from_return(origin, first, sites.len());
            }
            continue;
        }
        // A value handed to a method that dereferences it is NP_NULL_PARAM_DEREF (it only may be null) or, when it
        // is certainly null, the variant for the kind of call. A value dereferenced at several places past a
        // split is NP_GUARANTEED_DEREF, which is not reported here. Nothing that only may be null is reported when a
        // check call starts after the place it came from.
        if first.tag != NULL && (sites.len() > 1 || reporter.is_checked(origin)) {
            continue;
        }
        let name = shown(unit, origin, first);
        if super::hardened() && given::never_null(unit, &shared.calls, origin, first, &name) {
            continue;
        }
        match (first.how, first.tag) {
            // A value certainly null handed to a parameter marked never null is NP_NONNULL_PARAM_VIOLATION.
            (How::Parameter, NULL) if unit.marked_arguments.contains(&first.of.id()) => {}
            (How::Parameter, _) => {
                handed::report(shared.context, unit, flow, first, label, line(shared.context, first));
            }
            (_, NULL) => reporter.always(first, name),
            _ => reporter.sometimes(first, name, is_last),
        }
    }
}

/// Reports the dereferences of one body.
struct Reporter<'r, 'c, 'u, 'f, 'g, 'a> {
    context: &'c Context<'a>,
    unit: &'r Unit<'u, 'a>,
    flow: &'r Flow<'f, 'g, 'a>,
    label: &'r str,
    checks: std::cell::OnceCell<checked::Checks>,
    returned: std::collections::HashSet<(usize, Option<String>)>,
    dereferenced: std::collections::HashSet<(usize, String)>,
}

impl<'a> Reporter<'_, '_, '_, '_, '_, 'a> {
    fn is_checked(&self, origin: &Origin) -> bool {
        let body = self.unit.body;
        let checks = self.checks.get_or_init(|| checked::Checks::of(self.context, body));
        checks.after(origin.node, body)
    }

    /// One finding for each called method and line, however many of its results are dereferenced there.
    fn from_return(&mut self, origin: &Origin, first: &Site<'a>, count: usize) {
        let (context, unit, label) = (self.context, self.unit, self.label);
        let at = line(context, first);
        if !self.returned.insert((at, origin.name.clone())) {
            return;
        }
        // SpotBugs names the local or field the result was stored in, a nameless local for the copy javac makes of
        // an iterated array, a switched-on string or a locked value, else the called method as the reading class
        // sees it.
        let place = match first.named.filter(|_| !first.phi).map(|path| &unit.finder.all[path]) {
            Some(path) if path.field => format!("member:{}", path.full),
            Some(path) => super::place::variable(label, &path.shown),
            None if copied(unit, first.at) => super::place::variable(label, "?"),
            None => {
                let reader = names::binary(context, unit.finder.class);
                let called = origin.name.as_deref().unwrap_or("?");
                let package = names::package_of(&reader);
                let shown = called.strip_prefix(&format!("{reader}.")).unwrap_or(called);
                let in_package = shown.strip_prefix(&format!("{package}."));
                let shown = in_package.filter(|_| !package.is_empty()).unwrap_or(shown);
                format!("{}|{package}@{shown}", super::place::function(called))
            }
        };
        let message = format!("Possible null pointer dereference in {label} due to return value of called method");
        // SpotBugs gives a result dereferenced whichever way the flow goes the high priority.
        let level = if count > 1 { 1 } else { 2 };
        context.report_listed(
            FROM_RETURN,
            first.at,
            at,
            message,
            place,
            level,
            vec![label.to_string()],
        );
    }

    /// A value that is certainly null. SpotBugs keeps one of the findings that name the same place on the same line.
    fn always(&mut self, first: &Site<'a>, name: String) {
        let at = line(self.context, first);
        let place = place_of(self.unit, self.label, &name);
        if !self.dereferenced.insert((at, place.clone())) {
            return;
        }
        let message = format!("Null pointer dereference of {name} in {}", self.label);
        // SpotBugs gives a local that is thrown while null one step less than a local that is dereferenced.
        let is_thrown = strip(first.at).kind() == "identifier"
            && parent(first.at).is_some_and(|holder| holder.kind() == "throw_statement");
        let level = if is_thrown { 2 } else { 1 };
        let listed = vec![name, self.label.to_string()];
        self.context
            .report_listed(ALWAYS, first.at, at, message, place, level, listed);
    }

    /// A value that is null on some path. SpotBugs names the local, the field under its own class, or for a value
    /// without a name the method.
    fn sometimes(&self, first: &Site<'a>, name: String, is_last: bool) {
        let (context, label) = (self.context, self.label);
        let at = line(context, first);
        let message = format!("Possible null pointer dereference of {name} in {label}");
        let place = match self.unit.finder.all.iter().find(|path| path.shown == name) {
            Some(path) if path.field => format!("member:{}", path.full),
            Some(_) => super::place::variable(label, &name),
            None => crate::java::spotbugs::place::function(label),
        };
        let is_excluded = || is_last || super::hardened() && chain::excluded(context, first.at, &name);
        let (check, message, level) = if first.exception {
            // A null that came only by the way a `switch` takes when no case matches.
            (EXCEPTION_PATH, format!("{message} on exception path"), 2)
        } else if is_excluded() {
            return;
        } else {
            (SOME_PATH, message, priority::of(self.unit, self.flow, first))
        };
        context.report_listed(
            check,
            first.at,
            at,
            message,
            place,
            level,
            vec![name, label.to_string()],
        );
    }
}

/// Whether the value is iterated as an array, switched on as a string or locked on: javac keeps it in a local without a
/// name.
fn copied(unit: &Unit, node: Node) -> bool {
    let mut value = node;
    while let Some(above) = parent(value).filter(|above| above.kind() == "parenthesized_expression") {
        value = above;
    }
    let Some(above) = parent(value) else { return false };
    let kind = unit.finder.context.resolver.type_of(strip(node));
    match above.kind() {
        "enhanced_for_statement" => matches!(kind, Some(crate::java::types::model::Type::Array(_))),
        "synchronized_statement" => true,
        "switch_expression" => {
            matches!(kind, Some(crate::java::types::model::Type::Class(name, _)) if name == "java.lang.String")
        }
        _ => false,
    }
}

/// The place SpotBugs' SARIF names for a dereferenced value: the field it was read from, or the local variable.
fn place_of(unit: &Unit, label: &str, name: &str) -> String {
    match unit.finder.all.iter().find(|path| path.shown == name) {
        Some(path) if path.field => format!("member:{}", path.full),
        _ => super::place::variable(label, name),
    }
}

fn update_null_fields(nulls: &mut HashMap<String, bool>, unit: &Unit, flow: &Flow, body: Node, init: &Initializer) {
    let Some(end) = flow.end_store.as_ref() else {
        nulls.clear();
        return;
    };
    if !init.fixed && flow.invalidated {
        nulls.retain(|_, of_this| !*of_this);
    }
    for (index, path) in unit.finder.all.iter().enumerate() {
        let relevant = path.field
            && if init.fixed {
                path.static_field
            } else {
                !path.static_field && path.key.starts_with("this.")
            };
        if !relevant {
            continue;
        }
        if !path.volatile && end[index].tag == NULL {
            nulls.insert(path.key.clone(), path.of_this);
        } else {
            nulls.remove(&path.key);
        }
    }
    if let Some((key, volatile, of_this)) = &init.assigned {
        if !volatile && flow.value_of(body).tag == NULL {
            nulls.insert(key.clone(), *of_this);
        } else {
            nulls.remove(key);
        }
    }
}

fn class<'a>(shared: &Shared<'_, 'a>, class: Node<'a>, own: &str) {
    let context = shared.context;
    let labels = Labels { context, own, class };
    let mut instance_nulls: HashMap<String, bool> = HashMap::new();
    let mut static_nulls: HashMap<String, bool> = HashMap::new();
    for member in body_children(class) {
        for MemberUnit {
            body,
            parameters,
            label,
            initializer,
        } in labels.units(member)
        {
            let seeded: HashSet<String> = match &initializer {
                Some(init) if init.fixed => static_nulls.keys().cloned().collect(),
                Some(_) => instance_nulls.keys().cloned().collect(),
                None => HashSet::new(),
            };
            if seeded.is_empty() && !effects::may_hold_null(shared, own, body) {
                continue;
            }
            let unit = Unit::build(shared, own, body, parameters, Mode::Report);
            let (starts, ends) = must::run(&unit);
            let mut flow = Flow::new(&unit, &starts, &ends);
            flow.run_with(&seeded);
            report(shared, &unit, &flow, &label);
            redundant::report(context, &unit, &flow, &label);
            if let Some(init) = &initializer {
                let target = if init.fixed {
                    &mut static_nulls
                } else {
                    &mut instance_nulls
                };
                update_null_fields(target, &unit, &flow, body, init);
            }
            for lambda in lambdas(body) {
                lambda_body(shared, own, lambda);
            }
        }
    }
}

/// The lambdas inside a body, those inside other lambdas too, but not those of anonymous classes.
fn lambdas(body: Node) -> Vec<Node> {
    let mut found = Vec::new();
    let mut pending = vec![body];
    while let Some(node) = pending.pop() {
        match node.kind() {
            "class_body" => continue,
            "lambda_expression" => found.push(node),
            _ => {}
        }
        pending.extend(children(node));
    }
    found
}

/// The body of a lambda is a method of its own: only the redundant tests and known-null reads are reported in it.
fn lambda_body<'a>(shared: &Shared<'_, 'a>, own: &str, lambda: Node<'a>) {
    let context = shared.context;
    let (Some(body), Some(label)) = (lambda.child_by_field_name("body"), names::lambda(context, lambda)) else {
        return;
    };
    let parameters = lambda
        .child_by_field_name("parameters")
        .filter(|parameters| parameters.kind() == "formal_parameters");
    let unit = Unit::build(shared, own, body, parameters, Mode::Report);
    let (starts, ends) = must::run(&unit);
    let mut flow = Flow::new(&unit, &starts, &ends);
    flow.run();
    redundant::report(context, &unit, &flow, &label);
}

/// Reports where a value that may be null is dereferenced in the methods, constructors and initializers of the
/// classes of a file. Callee summaries are shared by the classes of the file.
pub fn null_dereference<'a>(context: &Context<'a>, declared: &[Node<'a>]) {
    if !context.wants(&[
        FROM_RETURN,
        SOME_PATH,
        EXCEPTION_PATH,
        ALWAYS,
        PARAMETER,
        NONVIRTUAL,
        ALL_TARGETS,
        redundant::NONNULL_CHECK,
        redundant::NULL_CHECK,
        redundant::WOULD_THROW,
        redundant::KNOWN_NULL,
    ]) {
        return;
    }
    let shared = Shared::new(context);
    for declaration in declared {
        let Some(own) = context.resolver.scope.names.get(&declaration.id()) else {
            continue;
        };
        shared.next_class();
        class(&shared, *declaration, own);
    }
}

/// A bit per parameter that a method or constructor of the file dereferences on every path that leaves it
/// normally, as the null patterns work it out for calls; with `locks` off, locking on a parameter does not count
/// and the rules measured for `equals` apply. With `locks` on, locking counts, as does a dereference in a
/// `finally` or a `synchronized` block, but not one that a `catch` of `NullPointerException`, `RuntimeException` or
/// `Exception` around it would see (the rules measured for parameters marked as nullable).
pub fn dereferenced_parameters<'a>(context: &Context<'a>, own: &str, declaration: Node<'a>, locks: bool) -> u64 {
    let Some(body) = declaration.child_by_field_name("body") else {
        return 0;
    };
    let shared = Shared::new(context);
    let mut unit = Unit::build_with(
        &shared,
        own,
        body,
        declaration.child_by_field_name("parameters"),
        Mode::Dereferences,
        locks,
    );
    unit.catching = locks;
    let (entry, _) = must::run(&unit);
    unit.parameters
        .iter()
        .enumerate()
        .take(64)
        .filter(|(_, path)| must::has(&entry[0], **path))
        .fold(0, |bits, (position, _)| bits | 1 << position)
}

/// Whether SpotBugs takes the result of a method declared in the file as possibly null on purpose: marked
/// `@CheckForNull` (or a nickname), JSR-305 or SpotBugs `@Nullable`, `@UnknownNullness` or
/// `@Nonnull(when = MAYBE | UNKNOWN | NEVER)`, on itself or on a method it overrides.
pub fn declared_nullable(context: &Context, own: &str, declaration: Node) -> bool {
    const NULLABLE: &[&str] = &["javax.annotation.Nullable", "edu.umd.cs.findbugs.annotations.Nullable"];
    let resolver = context.resolver;
    let written = crate::java::helpers::annotation_names(context.file, declaration);
    if written.iter().any(|name| {
        resolver
            .class_name(declaration, name)
            .is_some_and(|full| NULLABLE.contains(&full.as_str()))
    }) {
        return true;
    }
    let name = declaration
        .child_by_field_name("name")
        .map_or_default(|name| context.text(name));
    let parameters = resolver.parameters(declaration.child_by_field_name("parameters")).0;
    let index = resolver.index;
    let found = index.get(own).and_then(|info| {
        info.methods
            .iter()
            .find(|method| method.name == name && method.parameters == parameters)
    });
    found.is_some_and(|method| marks::method(index, own, method) || marks::on_purpose(index, own, method))
}

/// The name SpotBugs' message gives a value null on some path, "null" when it gives none.
pub(super) fn shown(unit: &Unit, origin: &forward::Origin, first: &Site) -> String {
    let variable = first.path.map(|path| unit.finder.all[path].shown.clone());
    let certain = first.tag == NULL && origin.kind == Kind::Unnamed;
    // A `null` stored in a variable and met by other values: SpotBugs names it by how its way ended.
    let stored =
        first.tag != NULL && (origin.kind == Kind::Unnamed || origin.kind == Kind::Constant && origin.name.is_none());
    match stored {
        true if first.tail => Some("null".to_string()),
        true => variable.clone(),
        // A field whose value a local variable holds too is named after that variable.
        false if origin.kind == Kind::Field && first.path.is_some_and(|path| unit.finder.all[path].field) => first
            .named
            .map(|path| &unit.finder.all[path])
            .filter(|path| !path.field)
            .map(|path| path.shown.clone())
            .or(origin.name.clone()),
        false => origin.name.clone().filter(|_| !certain).or(variable),
    }
    .unwrap_or_else(|| "null".to_string())
}
