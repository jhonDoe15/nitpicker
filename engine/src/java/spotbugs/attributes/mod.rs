//! Patterns about fields other code can reach: PA_PUBLIC_PRIMITIVE_ATTRIBUTE (a public field the class itself
//! sets outside its constructors), the ten MS_* patterns of SpotBugs' MutableStaticFields (a public or protected
//! static field that code could change or that exposes a mutable array or collection), and SS_SHOULD_BE_STATIC (a
//! final instance field set to a constant), URF_* (`unread`), UWF_* with NP_UNWRITTEN_* (`unset`), and
//! MF_CLASS_MASKS_FIELD (`masked`). The field patterns hang on what every class of the run stores into and
//! reads from the field, so each file notes that and the run decides.
mod constants;
mod dropped;
mod elements;
mod masked;
mod settle;
mod unread;
mod unset;
mod unset_held;
mod unset_reads;
mod writes;

pub use constants::should_be_static;
pub use settle::{Attributes, compiled_public};
pub use writes::line as line_of;

use super::Context;
use super::fields::field_key;
use crate::engine::finding::Finding;
use crate::engine::source::{parent, walk};
use crate::java::helpers::has_modifier;
use crate::java::types::expr::unwrap;
use crate::java::types::model::flag;
use std::collections::HashSet;
use tree_sitter::Node;
use writes::Order;
pub(super) use writes::Phase;

pub const PATTERNS: &[&str] = &[
    "PA_PUBLIC_PRIMITIVE_ATTRIBUTE",
    elements::ARRAY,
    "MS_SHOULD_BE_FINAL",
    "MS_PKGPROTECT",
    "MS_FINAL_PKGPROTECT",
    "MS_SHOULD_BE_REFACTORED_TO_BE_FINAL",
    "MS_MUTABLE_HASHTABLE",
    "MS_OOI_PKGPROTECT",
    "MS_MUTABLE_ARRAY",
    "MS_CANNOT_BE_FINAL",
    "MS_MUTABLE_COLLECTION",
    "MS_MUTABLE_COLLECTION_PKGPROTECT",
    unread::UNREAD,
    unread::UNREAD_OPEN,
    unset::UNWRITTEN,
    unset::UNWRITTEN_OPEN,
    unset::NULL,
    unset_reads::READ,
    unset_reads::READ_OPEN,
    masked::PATTERN,
];

/// The JDK methods that look a field up by its name to write it.
const LOOKUPS: &[&str] = &[
    "findSetter",
    "findVarHandle",
    "getDeclaredField",
    "getField",
    "newUpdater",
];

#[derive(Clone)]
/// One load or store of a field of the run.
pub struct Write {
    pub store: bool,
    /// The package of the class that makes it.
    pub package: String,
    pub key: (String, String),
    pub by: String,
    pub order: Order,
    /// Where the access sits in the class file: lambdas last, then by method, initializers in the first constructor
    /// that runs them.
    pub code: writes::Code,
    /// A load or store that only copies the field into itself on the same object, `this.f = this.f`.
    pub copy: bool,
    /// A double assignment of the same field, `f = f = expr`.
    pub file: String,
    pub line: usize,
    /// The stored value is an array with no elements.
    pub empty: bool,
    /// The stored value is a new mutable collection (`new ArrayList<>()`, `Arrays.asList(..)`).
    pub collection: bool,
    /// The store sits in a method named `init` or `initialize`, which SpotBugs takes for part of construction.
    pub setup: bool,
    /// A store in code SpotBugs does not take for part of construction.
    pub late: bool,
    /// The stored value is a written `null`.
    pub null: bool,
}

impl Write {
    /// Whether the access gives the field a value: a store that isn't a copy the field's own class makes of it.
    pub fn gives(&self) -> bool {
        self.store && !(self.copy && self.by == self.key.0)
    }
}

/// What one file tells about the fields of the run.
#[derive(Default)]
pub struct Notes {
    pub writes: Vec<Write>,
    /// Fields declared in the file, with the file and the patterns a `@SuppressFBWarnings` around them turns off.
    pub quiet: Vec<((String, String), (String, Vec<&'static str>))>,
    /// Stores into an element of a field's array, `f[i] = v`, by the field they load the array from.
    pub elements: Vec<Write>,
    /// Dereferences of fields the file gives no value, reported when nothing else of the run does either.
    pub unset: Vec<((String, String), Finding)>,
    /// Names of fields the file stores into on an object of a type the engine cannot tell.
    pub unsure: HashSet<String>,
    /// The `transient` fields the file declares.
    pub transient: Vec<(String, String)>,
}

fn quiet(context: &Context, declaration: Node) -> Vec<&'static str> {
    PATTERNS
        .iter()
        .copied()
        .filter(|pattern| {
            !context.wants(&[pattern])
                || context.suppressed(pattern, declaration)
                || context.suppressed_by_methods(pattern, declaration)
        })
        .collect()
}

/// Whether the code goes on with the value a store leaves behind (`a = b = null`).
fn passed_on(node: Node) -> bool {
    let mut store = Some(node);
    while let Some(part) = store.filter(|part| part.kind() != "assignment_expression") {
        store = if matches!(part.kind(), "identifier" | "field_access" | "parenthesized_expression") {
            parent(part)
        } else {
            None
        };
    }
    store.and_then(parent).is_some_and(|above| {
        !matches!(
            above.kind(),
            "expression_statement" | "for_statement" | "lambda_expression"
        )
    })
}

/// Whether a use of a field reads it: anything but the left side of a plain `=`.
pub(super) fn reads(usage: Node) -> bool {
    let Some(above) = parent(usage) else {
        return true;
    };
    let plain = above.kind() == "assignment_expression"
        && above
            .child_by_field_name("left")
            .is_some_and(|left| left.id() == usage.id())
        && above
            .child_by_field_name("operator")
            .is_some_and(|operator| operator.kind() == "=");
    !plain
}

/// Whether a name stands for a value the code loads, not for a declaration, a label, a method or a type.
pub(super) fn loaded(usage: Node) -> bool {
    if usage.kind() != "identifier" {
        return usage.kind() == "field_access";
    }
    let Some(above) = parent(usage) else {
        return true;
    };
    let is = |field: &str| {
        above
            .child_by_field_name(field)
            .is_some_and(|part| part.id() == usage.id())
    };
    match above.kind() {
        "field_access" | "method_invocation" => is("object"),
        "variable_declarator" => is("value"),
        "lambda_expression" => is("body"),
        "element_value_pair" => is("value"),
        "method_reference" => above.named_child(0).is_some_and(|first| first.id() == usage.id()),
        "scoped_identifier"
        | "labeled_statement"
        | "break_statement"
        | "continue_statement"
        | "inferred_parameters"
        | "formal_parameter"
        | "catch_formal_parameter"
        | "enum_constant"
        | "resource"
        | "type_pattern"
        | "record_pattern_component"
        | "receiver_parameter"
        | "spread_parameter" => false,
        _ => !is("name"),
    }
}

/// The loads, stores and field declarations of the file. `names` names the fields whose loads count.
pub fn gather(context: &Context, names: &HashSet<String>) -> Notes {
    let mut notes = Notes::default();
    if !context.wants(PATTERNS) {
        return notes;
    }
    let path = context.file.path.clone();
    let known = std::cell::RefCell::new(writes::Constructors::new());
    let seen = std::cell::RefCell::new(std::collections::HashMap::new());
    let setups = std::cell::RefCell::new(masked::Setups::new());
    let access = |key: (String, String), node: Node, value: Option<Node>, store: bool| {
        let (Some(by), Some(mut order)) = (
            writes::writer(context, node),
            writes::order(node, &mut known.borrow_mut()),
        ) else {
            return None;
        };
        if node.kind() == "variable_declarator" && order.0 == Phase::Construct && made_static(context, &key) {
            order = (Phase::StaticInit, 0, 0, order.3);
        }
        let empty = value.is_some_and(|value| writes::empty_array(context, value));
        let collection = value.is_some_and(|value| writes::mutable_collection(context, value));
        let setup = writes::setup(context, node);
        let line = writes::line(context, node, store);
        let code = writes::code(node, &mut known.borrow_mut());
        let copy = if store {
            writes::self_assigns(context, node)
        } else {
            writes::copies_itself(context, node)
        };
        let late = store && masked::late(context, node, order.0, setup, &mut setups.borrow_mut());
        Some(Write {
            store,
            package: context.resolver.scope.package.clone(),
            key,
            by,
            order,
            code,
            copy,
            file: path.clone(),
            line,
            empty,
            collection,
            setup,
            late,
            null: value.is_some_and(|value| unwrap(value).kind() == "null_literal") && !passed_on(node),
        })
    };
    walk(context.file.tree.root_node(), |node| match node.kind() {
        "variable_declarator" => {
            let Some(declaration) =
                parent(node).filter(|holder| matches!(holder.kind(), "field_declaration" | "constant_declaration"))
            else {
                return;
            };
            let (Some(class), Some(name)) = (writes::writer(context, node), node.child_by_field_name("name")) else {
                return;
            };
            let key = (class, context.text(name).to_string());
            let mut off = quiet(context, declaration);
            if !has_modifier(declaration, "static") && super::lombok::reads_field(context, declaration) {
                off.extend([unread::UNREAD, unread::UNREAD_OPEN]);
            }
            notes.quiet.push((key.clone(), (path.clone(), off)));
            if has_modifier(declaration, "transient") {
                notes.transient.push(key.clone());
            }
            let constant = has_modifier(declaration, "final")
                && context
                    .resolver
                    .index
                    .constant_field(&key.0, &key.1, &|_| false, true, 0);
            if let Some(value) = node.child_by_field_name("value").filter(|_| !constant) {
                notes.writes.extend(access(key, node, Some(value), true));
            }
        }
        "assignment_expression" => {
            let Some(left) = node.child_by_field_name("left") else {
                return;
            };
            if let Some(key) = field_key(context, left) {
                notes
                    .writes
                    .extend(access(key, node, node.child_by_field_name("right"), true));
            } else if let Some(key) = elements::target(context, left) {
                notes.elements.extend(access(key, node, None, true));
            } else {
                notes.unsure.extend(unsure(context, unwrap(left)));
            }
        }
        "method_invocation" if super::hardened() => notes.unsure.extend(looked_up(context, node)),
        "update_expression" => {
            let operand = crate::engine::source::named_children(node)
                .into_iter()
                .find(|part| !part.kind().ends_with("comment"));
            let operand = operand.map(unwrap);
            if let Some(key) = operand.and_then(|operand| field_key(context, operand)) {
                notes.writes.extend(access(key, node, None, true));
            } else if let Some(key) = operand.and_then(|operand| elements::target(context, operand)) {
                notes.elements.extend(access(key, node, None, true));
            }
        }
        "identifier" | "field_access" => {
            let name = if node.kind() == "identifier" {
                Some(node)
            } else {
                node.child_by_field_name("field")
            };
            let wanted = name.is_some_and(|name| names.contains(context.text(name)));
            if wanted
                && loaded(node)
                && reads(node)
                && !dropped::dropped(context, node, &mut seen.borrow_mut())
                && let Some(key) = field_key(context, node)
            {
                notes.writes.extend(access(key, node, None, false));
            }
        }
        _ => {}
    });
    let finals = null_finals(context, names, &notes);
    if !finals.is_empty() {
        walk(context.file.tree.root_node(), |node| {
            let name = node.child_by_field_name("field").unwrap_or(node);
            if matches!(node.kind(), "identifier" | "field_access")
                && finals.contains(context.text(name))
                && loaded(node)
                && reads(node)
                && let Some(key) = field_key(context, node)
            {
                notes.writes.extend(access(key, node, None, false));
            }
        });
    }
    written_accesses(context, names, &mut notes);
    notes.unset = unset_reads::gather(context, &notes);
    notes
}

/// The name of the field in `object.field` when the type of the object is not known.
fn unsure(context: &Context, target: Node) -> Option<String> {
    let object = target
        .child_by_field_name("object")
        .filter(|_| target.kind() == "field_access")?;
    let known = object.kind() == "this" || context.resolver.receiver(object).is_some();
    let name = target.child_by_field_name("field")?;
    (!known).then(|| context.text(name).to_string())
}

/// The field names a call hands to reflection, a field updater or a method handle, which may then set the field.
fn looked_up(context: &Context, call: Node) -> Vec<String> {
    let named = call
        .child_by_field_name("name")
        .is_some_and(|name| LOOKUPS.contains(&context.text(name)));
    if !named {
        return Vec::new();
    }
    let given = crate::java::helpers::arguments(call);
    let texts = given.into_iter().filter(|value| value.kind() == "string_literal");
    texts
        .map(|text| context.text(text).trim_matches('"').to_string())
        .collect()
}

/// The final fields the file stores a written `null` into, whose loads the first pass left out.
fn null_finals(context: &Context, names: &HashSet<String>, notes: &Notes) -> HashSet<String> {
    let index = context.resolver.index;
    let left_out = |write: &&Write| {
        let (class, name) = &write.key;
        write.store
            && write.null
            && !names.contains(name)
            && index
                .field(class, name)
                .is_some_and(|(_, field)| field.flags & flag::FINAL != 0)
    };
    let stored = notes.writes.iter().filter(left_out);
    stored.map(|write| write.key.1.clone()).collect()
}

/// A field the source declares without `static` that the class file has static: `@UtilityClass` makes it so.
fn made_static(context: &Context, key: &(String, String)) -> bool {
    let written = super::lombok::compiled(context, &key.0).and_then(|class| class.field(&key.1));
    written.is_some_and(|field| field.access & crate::java::types::compiled::ACC_STATIC != 0)
}

/// The loads and stores of the methods Lombok wrote, from the class files: SpotBugs meets them after the
/// hand-written members of the same kind. A constructor Lombok wrote also runs the field initializers, which the
/// source already gives: only the code on the constructor's own line counts.
fn written_accesses(context: &Context, names: &HashSet<String>, notes: &mut Notes) {
    let path = &context.file.path;
    let mut classes: Vec<&String> = context.classes.keys().collect();
    classes.sort();
    for class in classes {
        let Some(node) = context.classes.get(class) else {
            continue;
        };
        let declared = node.child_by_field_name("body").map_or(0, |body| {
            super::place::members(body)
                .iter()
                .filter(|member| member.kind().ends_with("constructor_declaration"))
                .count()
        });
        let mut made = 0;
        for (place, method) in super::lombok::written(context, class).enumerate() {
            let order = |at: usize| match method.name.as_str() {
                "<init>" => (Phase::Construct, declared + made, 1, at),
                "<clinit>" => (Phase::StaticInit, 0, 1, at),
                _ => (Phase::Method, 0, 1, usize::MAX / 2 + place * 65_536 + at),
            };
            for (at, access) in method.accesses.iter().enumerate() {
                let own_line = method.name != "<init>" || Some(access.line) == method.entry_line;
                let Some(owner) = context.project.binaries.get(&access.owner).filter(|_| own_line) else {
                    continue;
                };
                if !access.store && !names.contains(&access.name) {
                    continue;
                }
                let key = (owner.clone(), access.name.clone());
                let package = context.resolver.scope.package.clone();
                notes.writes.push(Write {
                    store: access.store,
                    package,
                    key,
                    by: class.clone(),
                    order: order(at),
                    code: (false, usize::MAX - 1, 1, place * 65_536 + at),
                    copy: false,
                    file: path.clone(),
                    line: access.line,
                    empty: false,
                    collection: false,
                    setup: false,
                    late: method.name != "<init>",
                    null: false,
                });
            }
            made += usize::from(method.name == "<init>");
        }
    }
}

/// Whether a store sits in the static initializer of the class that declares the field.
pub fn initializes(write: &Write) -> bool {
    write.store && write.order.0 == Phase::StaticInit && write.by == write.key.0
}

/// Whether a store sits in a method of the class that declares the field, not in one of its constructors or its
/// static initializer.
pub fn sets_inside(write: &Write) -> bool {
    let method = write.order.0 == Phase::Lambda || (write.order.0 == Phase::Method && !write.setup);
    write.store && method && write.by == write.key.0
}
