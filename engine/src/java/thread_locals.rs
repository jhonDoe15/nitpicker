//! `ThreadLocalNeverRemoved`: a `ThreadLocal`, `InheritableThreadLocal` or Netty `FastThreadLocal` field that the
//! project sets and never clears anywhere. A pooled thread keeps the value for the next request or task.
//!
//! A single file cannot tell a leak from a per-thread cache (#2009: the single-file prototype matched caches), so
//! every file adds what it does with such fields, and `finish` reports at the field once the whole run is read.
//! The rule stays quiet whenever the code could clear the value where it cannot see: the field is public or
//! protected, passed, returned or stored somewhere, Lombok writes a getter for it, its type is a subclass, or it has
//! an initial value (a cache). A setter of the field's own class that only hands its one parameter to `set`
//! (`static void setCurrent(T value) { current.set(value); }`) clears the field wherever any main file calls it with
//! `null` or inside a `finally` block (#4051): a reset hook that runs around every request often clears many such
//! fields this way. The Java preset runs it once per module over the module's main sources
//! (`--main-roots`), in the engine run that stands in for PMD, and prints it as `pmd/ThreadLocalNeverRemoved`.
use super::helpers::{annotation_names, declarators};
use super::types::expr::{Binding, Receiver, unwrap};
use super::helpers::under_any;
use super::types::index::TypeIndex;
use super::types::model::flag;
use super::types::project::JavaProject;
use super::types::scope::{FileScope, Resolver, enclosing_types};
use crate::engine::source::{SourceFile, parent, walk};
use crate::engine::{FileRule, Project, finding::Finding};
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};
use tree_sitter::Node;

pub const ID: &str = "ThreadLocalNeverRemoved";

const FAST: &str = "io.netty.util.concurrent.FastThreadLocal";
/// Only these exact types: a subclass can clear the value in a method of its own.
const TYPES: &[&str] = &["java.lang.ThreadLocal", "java.lang.InheritableThreadLocal", FAST];
/// Lombok annotations that write a getter, through which the field leaves the code the rule reads.
const GETTERS: &[&str] = &["Getter", "Data", "Value", "lombok.Getter", "lombok.Data", "lombok.Value"];

const MESSAGE: &str = "Remove the value when the work that set it ends: call remove() in a finally block around that \
work, or in the afterCompletion callback of the interceptor that set it. The project sets this ThreadLocal and never \
removes it, so a pooled thread keeps the value for the next request or task, and the value's class loader cannot be \
unloaded. A per-thread cache belongs in ThreadLocal.withInitial with no set. An exception fits a value meant to live \
as long as a thread the project starts and ends itself.";

/// A field: the class that declares it and its name.
type Key = (String, String);
/// A method: the class that declares it and its name.
type MethodKey = (String, String);

struct Declared {
    key: Key,
    file: String,
    line: usize,
    column: usize,
    fast: bool,
}

#[derive(Default)]
struct Facts {
    declared: Vec<Declared>,
    /// Fields with a `set(value)` that can leave the value behind on a pooled thread.
    set: HashSet<Key>,
    /// Fields cleared somewhere: `remove()`, `set(null)`, or a `set` in a `finally` block (the save and restore idiom).
    cleared: HashSet<Key>,
    /// Fields whose value can be cleared where the rule does not look: used other than through `set`, `get` or
    /// `remove`, or with an initial value, a Lombok getter or an anonymous subclass.
    unknown: HashSet<Key>,
    /// `FastThreadLocal.removeAll()` is called: it clears every `FastThreadLocal` of the thread.
    remove_all: bool,
    /// Setters that only pass their one parameter on to the field's `set`.
    setters: HashMap<MethodKey, Key>,
    /// One-argument methods called with `null`, or inside a `finally` block: through a setter, a clear.
    resets: HashSet<MethodKey>,
}

impl Facts {
    fn merge(&mut self, other: Facts) {
        self.declared.extend(other.declared);
        self.set.extend(other.set);
        self.cleared.extend(other.cleared);
        self.unknown.extend(other.unknown);
        self.remove_all |= other.remove_all;
        self.setters.extend(other.setters);
        self.resets.extend(other.resets);
    }
}

#[derive(Default)]
pub struct ThreadLocalNeverRemoved {
    facts: Mutex<Facts>,
    /// What a file must spell to be read.
    names: OnceLock<Names>,
}

/// The names of the source classes' fields of `TYPES`, and of the one-parameter methods of the classes that declare
/// them (the setters' candidates): a file that spells none of them is not read.
struct Names {
    fields: HashSet<String>,
    setters: HashSet<String>,
}

fn names_of(project: &JavaProject) -> Names {
    let classes = project.sources.keys().filter_map(|class| project.index.get(class));
    let holders: Vec<_> = classes.filter(|class| class.fields.iter().any(|field| TYPES.contains(&field.kind.name().as_str()))).collect();
    let fields = holders.iter().flat_map(|class| class.fields.iter()).filter(|field| TYPES.contains(&field.kind.name().as_str()));
    let methods = holders.iter().flat_map(|class| class.methods.iter()).filter(|method| method.parameters.len() == 1);
    Names { fields: fields.map(|field| field.name.clone()).collect(), setters: methods.map(|method| method.name.clone()).collect() }
}

impl FileRule for ThreadLocalNeverRemoved {
    fn id(&self) -> &'static str {
        ID
    }
    fn needs_project(&self) -> bool {
        true
    }
    fn check(&self, _file: &SourceFile, _out: &mut Vec<Finding>) {}
    fn check_in(&self, file: &SourceFile, project: &Project, _out: &mut Vec<Finding>) {
        let Some(project) = project.downcast_ref::<JavaProject>() else { return };
        // With `--main-roots`, only main code counts: a test's set or remove says nothing about a pooled thread.
        let roots = crate::engine::settings::paths("--main-roots");
        if !roots.is_empty() && !under_any(&file.path, &roots) {
            return;
        }
        let names = self.names.get_or_init(|| names_of(project));
        let spelled = |set: &HashSet<String>| set.iter().any(|name| file.text.contains(name.as_str()));
        if !file.text.contains("removeAll") && !spelled(&names.fields) && !spelled(&names.setters) {
            return;
        }
        let scope = FileScope::of(file);
        let resolver = Resolver::new(&project.index, file, &scope);
        let found = file_facts(file, &scope, &resolver, &project.index, names);
        self.facts.lock().expect("facts").merge(found);
    }
    fn finish(&self, _project: &Project, out: &mut Vec<Finding>) {
        let facts = self.facts.lock().expect("facts");
        let mut seen = HashSet::new();
        for field in &facts.declared {
            let by_setter = facts.setters.iter().any(|(setter, key)| *key == field.key && facts.resets.contains(setter));
            let reported = facts.set.contains(&field.key)
                && !facts.cleared.contains(&field.key)
                && !by_setter
                && !facts.unknown.contains(&field.key)
                && !(field.fast && facts.remove_all);
            if reported && seen.insert(&field.key) {
                out.push(Finding {
                    file: field.file.clone(),
                    line: field.line,
                    column: field.column,
                    rule: ID.to_string(),
                    message: MESSAGE.to_string(),
                    symbol: None,
                    priority: None,
                    arguments: None,
                    end: None,
                });
            }
        }
    }
}

fn file_facts(file: &SourceFile, scope: &FileScope, resolver: &Resolver, index: &TypeIndex, names: &Names) -> Facts {
    let mut facts = Facts::default();
    walk(file.tree.root_node(), |node| match node.kind() {
        "field_declaration" | "constant_declaration" => declaration(file, scope, index, node, &mut facts),
        "identifier" if names.fields.contains(file.text_of(node)) => {
            if let Some((reference, key)) = field_reference(file, scope, resolver, index, node) {
                use_of(file, scope, index, reference, key, &mut facts);
            }
        }
        "method_invocation" => {
            let named = node.child_by_field_name("name").is_some_and(|name| file.text_of(name) == "removeAll");
            let object = node.child_by_field_name("object");
            if named && object.is_some_and(|object| matches!(resolver.receiver(object), Some(Receiver::Static(class)) if class == FAST)) {
                facts.remove_all = true;
            }
            if let Some(reset) = reset_call(file, resolver, &names.setters, node) {
                facts.resets.insert(reset);
            }
        }
        _ => {}
    });
    facts
}

fn declaration(file: &SourceFile, scope: &FileScope, index: &TypeIndex, node: Node, facts: &mut Facts) {
    let Some(class) = enclosing_types(scope, node).into_iter().next() else { return };
    let lombok = |holder: Node| annotation_names(file, holder).iter().any(|name| GETTERS.contains(name));
    let class_getter = parent(node).and_then(parent).is_some_and(lombok);
    for declarator in declarators(node) {
        let Some(name) = declarator.child_by_field_name("name") else { continue };
        let Some((owner, field)) = index.field(&class, file.text_of(name)) else { continue };
        let kind = field.kind.name();
        if owner.name != class || !TYPES.contains(&kind.as_str()) {
            continue;
        }
        let key = (class.clone(), field.name.clone());
        let initial = declarator.child_by_field_name("value").map(unwrap).is_some_and(|value| match value.kind() {
            "method_invocation" => value.child_by_field_name("name").is_some_and(|called| file.text_of(called) == "withInitial"),
            "object_creation_expression" => value.child_by_field_name("body").is_some()
                || value.named_children(&mut value.walk()).any(|part| part.kind() == "class_body"),
            _ => false,
        });
        // A public or protected field (an interface's included) is open to code outside the run: another module of
        // the build, which has a run of its own, or a library's users.
        let open = owner.is_interface || field.flags & (flag::PUBLIC | flag::PROTECTED) != 0;
        if initial || class_getter || lombok(node) || open {
            facts.unknown.insert(key.clone());
        }
        facts.declared.push(Declared { key, file: file.path.clone(), line: file.line(name), column: file.column(name), fast: kind == FAST });
    }
}

/// The expression an identifier stands for when it names one of the fields of `TYPES`, and that field.
fn field_reference<'t>(file: &SourceFile, scope: &FileScope, resolver: &Resolver, index: &TypeIndex, identifier: Node<'t>) -> Option<(Node<'t>, Key)> {
    let up = parent(identifier)?;
    let name = file.text_of(identifier);
    let is = |part: &str| up.child_by_field_name(part).is_some_and(|found| found.id() == identifier.id());
    let (reference, owner, field) = if up.kind() == "field_access" && is("field") {
        let object = up.child_by_field_name("object")?;
        let class = match object.kind() {
            "this" => enclosing_types(scope, up).into_iter().next()?,
            "super" => return None,
            _ => match resolver.receiver(object)? {
                Receiver::Static(class) => class,
                Receiver::Value(kind) => kind.name(),
            },
        };
        let (owner, field) = index.field(&class, name)?;
        (up, owner, field)
    } else {
        // The name of a method, declarator, annotation element, label or package is no use of a field.
        if is("name") || is("key") || matches!(up.kind(), "scoped_identifier" | "labeled_statement" | "break_statement" | "continue_statement") {
            return None;
        }
        if up.kind() == "method_reference" && up.named_child(0).is_none_or(|first| first.id() != identifier.id()) {
            return None;
        }
        let Binding::Field(_, owner, field) = resolver.binding(identifier, name)? else { return None };
        (identifier, owner, field)
    };
    TYPES.contains(&field.kind.name().as_str()).then(|| (reference, (owner.name.clone(), field.name.clone())))
}

/// What one use of a field does to it.
fn use_of(file: &SourceFile, scope: &FileScope, index: &TypeIndex, reference: Node, key: Key, facts: &mut Facts) {
    let mut at = reference;
    while let Some(up) = parent(at).filter(|up| up.kind() == "parenthesized_expression") {
        at = up;
    }
    let Some(up) = parent(at) else { return };
    let receiver = up.kind() == "method_invocation" && up.child_by_field_name("object").is_some_and(|object| object.id() == at.id());
    if up.kind() == "assignment_expression" && up.child_by_field_name("left").is_some_and(|left| left.id() == at.id()) {
        return;
    }
    if !receiver {
        facts.unknown.insert(key);
        return;
    }
    let method = up.child_by_field_name("name").map(|name| file.text_of(name)).unwrap_or_default();
    let arguments = arguments_of(up);
    if let ("set", [value]) = (method, arguments.as_slice()) {
        if let Some(setter) = passing_setter(file, scope, index, up, *value).filter(|setter| setter.0 == key.0) {
            facts.setters.insert(setter, key.clone());
        }
    }
    match (method, arguments.as_slice()) {
        ("remove", []) => {
            facts.cleared.insert(key);
        }
        ("set", [value]) if unwrap(*value).kind() == "null_literal" || in_finally(up) => {
            facts.cleared.insert(key);
        }
        ("set", [_]) if !dies_with_thread(file, scope, index, up) => {
            facts.set.insert(key);
        }
        _ => {}
    }
}

/// The arguments of a call, comments left out.
fn arguments_of(call: Node) -> Vec<Node> {
    let list = call.child_by_field_name("arguments");
    list.map(|list| list.named_children(&mut list.walk()).filter(|part| !part.kind().ends_with("comment")).collect()).unwrap_or_default()
}

/// The method a call with one argument runs when that argument is `null` or the call sits in a `finally` block, for
/// the names of the setters' candidates only.
fn reset_call(file: &SourceFile, resolver: &Resolver, setters: &HashSet<String>, call: Node) -> Option<MethodKey> {
    let name = file.text_of(call.child_by_field_name("name")?);
    let [argument] = arguments_of(call)[..] else { return None };
    if !setters.contains(name) || (unwrap(argument).kind() != "null_literal" && !in_finally(call)) {
        return None;
    }
    let resolved = resolver.resolve_call(call)?;
    (resolved.method.parameters.len() == 1).then(|| (resolved.declaring, resolved.method.name))
}

/// The method around `field.set(value)` when it is a setter of the field's own class that does nothing else and
/// passes its one parameter on: `value` is the parameter, or `parameter != null ? ... : null`, so a `null` argument
/// clears the field. An overloaded name is left out, since a call cannot be told apart by name.
fn passing_setter(file: &SourceFile, scope: &FileScope, index: &TypeIndex, call: Node, value: Node) -> Option<MethodKey> {
    let statement = parent(call).filter(|up| up.kind() == "expression_statement")?;
    let body = parent(statement).filter(|up| up.kind() == "block")?;
    let method = parent(body).filter(|up| up.kind() == "method_declaration")?;
    let lone = body.named_children(&mut body.walk()).filter(|part| !part.kind().ends_with("comment")).count() == 1;
    let parameters = method.child_by_field_name("parameters")?;
    let formal: Vec<Node> = parameters.named_children(&mut parameters.walk()).filter(|part| !part.kind().ends_with("comment")).collect();
    let [only] = formal[..] else { return None };
    let parameter = file.text_of(only.child_by_field_name("name")?);
    if !lone || only.kind() != "formal_parameter" || !keeps_null(file, unwrap(value), parameter) {
        return None;
    }
    let class = enclosing_types(scope, method).into_iter().next()?;
    let name = file.text_of(method.child_by_field_name("name")?);
    let info = index.get(&class)?;
    let single = info.methods.iter().filter(|candidate| candidate.name == name && candidate.parameters.len() == 1).count() == 1;
    single.then(|| (class, name.to_string()))
}

/// `value` is `parameter`, or a conditional that gives `null` when `parameter` is `null`.
fn keeps_null(file: &SourceFile, value: Node, parameter: &str) -> bool {
    let is_parameter = |node: Node| node.kind() == "identifier" && file.text_of(node) == parameter;
    if is_parameter(value) {
        return true;
    }
    let side = |name: &str| value.child_by_field_name(name).map(unwrap);
    let Some(test) = side("condition").filter(|_| value.kind() == "ternary_expression") else { return false };
    let operator = test.child_by_field_name("operator").map(|op| file.text_of(op)).unwrap_or_default();
    let operands = [test.child_by_field_name("left"), test.child_by_field_name("right")];
    let null_check = operands.iter().flatten().any(|part| is_parameter(*part)) && operands.iter().flatten().any(|part| part.kind() == "null_literal");
    let null_when = match operator {
        "!=" => side("alternative"),
        "==" => side("consequence"),
        _ => None,
    };
    null_check && null_when.is_some_and(|part| part.kind() == "null_literal")
}

/// Inside a `finally` block of the method, lambda or initializer around the call.
fn in_finally(call: Node) -> bool {
    let mut current = parent(call);
    while let Some(at) = current {
        match at.kind() {
            "finally_clause" => return true,
            "method_declaration" | "constructor_declaration" | "lambda_expression" | "class_body" | "static_initializer" => return false,
            _ => current = parent(at),
        }
    }
    false
}

/// A `set` whose thread ends with the work: in a `main` method, or in a `Thread` subclass, whose thread dies with
/// its values.
fn dies_with_thread(file: &SourceFile, scope: &FileScope, index: &TypeIndex, call: Node) -> bool {
    let mut current = parent(call);
    while let Some(at) = current {
        if at.kind() == "method_declaration" {
            let main = at.child_by_field_name("name").is_some_and(|name| file.text_of(name) == "main")
                && super::helpers::has_modifier(at, "static");
            if main {
                return true;
            }
            break;
        }
        current = parent(at);
    }
    enclosing_types(scope, call).into_iter().next().is_some_and(|class| class != "java.lang.Thread" && index.is_subtype(&class, "java.lang.Thread"))
}
