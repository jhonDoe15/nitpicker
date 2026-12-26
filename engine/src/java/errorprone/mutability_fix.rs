//! The fixes MixedMutabilityReturnType suggests: return immutable copies, or build the result with a builder.
use super::Context;
use super::fix_helpers::qualify_type;
use super::fixes::Fix;
use super::throws::can_be_overridden;
use super::vars::{Named, named};
use crate::engine::source::{parent, walk};
use crate::java::types::model::Type;
use tree_sitter::Node;

struct Details {
    matches: fn(&Context, &Type) -> bool,
    immutable: &'static str,
    appenders: [&'static str; 2],
    owner: &'static str,
    skip: &'static str,
}

fn under(context: &Context, kind: &Type, above: &str) -> bool {
    matches!(kind, Type::Class(..)) && context.resolver.index.is_subtype(&kind.erased().name(), above)
}

const DETAILS: [Details; 4] = [
    Details {
        matches: |context, kind| under(context, kind, "com.google.common.collect.BiMap"),
        immutable: "com.google.common.collect.ImmutableBiMap",
        appenders: ["put", "putAll"],
        owner: "com.google.common.collect.BiMap",
        skip: "",
    },
    Details {
        matches: |context, kind| {
            under(context, kind, "java.util.Map") && !under(context, kind, "com.google.common.collect.BiMap")
        },
        immutable: "com.google.common.collect.ImmutableMap",
        appenders: ["put", "putAll"],
        owner: "java.util.Map",
        skip: "java.util.SortedMap",
    },
    Details {
        matches: |context, kind| under(context, kind, "java.util.List"),
        immutable: "com.google.common.collect.ImmutableList",
        appenders: ["add", "addAll"],
        owner: "java.util.List",
        skip: "",
    },
    Details {
        matches: |context, kind| under(context, kind, "java.util.Set"),
        immutable: "com.google.common.collect.ImmutableSet",
        appenders: ["add", "addAll"],
        owner: "java.util.Set",
        skip: "",
    },
];

fn erased_tree(written: Node) -> Node {
    if written.kind() == "generic_type" {
        written.named_child(0).unwrap_or(written)
    } else {
        written
    }
}

fn copy_of(context: &Context, expression: Node, details: &Details) -> Fix {
    let mut fix = Fix::new();
    let class = qualify_type(context, expression, details.immutable, &mut fix);
    fix.and(
        expression.start_byte(),
        expression.end_byte(),
        format!("{class}.copyOf({})", context.text(expression)),
    )
}

fn empty_initializer(context: &Context, value: Node) -> bool {
    match value.kind() {
        "object_creation_expression" => {
            let plain = value
                .child_by_field_name("arguments")
                .is_none_or(|list| list.named_child_count() == 0);
            let class = value
                .child_by_field_name("type")
                .and_then(|kind| context.resolver.type_node(kind))
                .map(|kind| kind.name());
            plain
                && matches!(class.as_deref(), Some("java.util.ArrayList" | "java.util.HashMap"))
                && value.child_by_field_name("body").is_none()
        }
        "method_invocation" => [
            "com.google.common.collect.Lists#newArrayList()",
            "com.google.common.collect.Lists#newLinkedList()",
            "com.google.common.collect.Sets#newHashSet()",
            "com.google.common.collect.Sets#newLinkedHashSet()",
        ]
        .iter()
        .any(|signature| context.resolver.matches_sig(value, signature)),
        _ => false,
    }
}

fn appends(context: &Context, call: Node, details: &Details) -> bool {
    let named = call
        .child_by_field_name("name")
        .map_or_default(|name| context.text(name));
    details.appenders.contains(&named)
        && context.resolver.resolve_call(call).is_some_and(|resolved| {
            !resolved.method.is_static
                && context
                    .resolver
                    .index
                    .is_subtype(&resolved.receiver.erased().name(), details.owner)
        })
}

/// Turns the local variable into a builder, when everything done to it allows that; `None` when it does not.
fn builder_fix(context: &Context, method: Node, declarator: Node, details: &Details) -> Option<Fix> {
    let mut turning = Turning {
        context,
        name: context.text(declarator.child_by_field_name("name")?),
        declarator,
        details,
        fix: Fix::new(),
        is_turned: false,
    };
    let mut is_possible = true;
    walk(method, |part| {
        is_possible = is_possible
            && if part.id() == declarator.id() {
                turning.declare()
            } else {
                !turning.is_named(part) || turning.follow(part)
            };
    });
    is_possible.then_some(turning.fix)
}

/// A local variable on the way to becoming a builder.
struct Turning<'c, 'a> {
    context: &'c Context<'a>,
    name: &'c str,
    declarator: Node<'a>,
    details: &'c Details,
    fix: Fix,
    /// Its declaration was changed.
    is_turned: bool,
}

impl Turning<'_, '_> {
    /// Makes the declaration hold a builder; `false` when what it starts with does not allow that.
    fn declare(&mut self) -> bool {
        let (context, part) = (self.context, self.declarator);
        let Some(value) = part.child_by_field_name("value") else {
            return false;
        };
        let skip = self.details.skip;
        let is_skipped = |kind: Type| !skip.is_empty() && under(context, &kind, skip);
        if !empty_initializer(context, value) || context.resolver.type_of(value).is_some_and(is_skipped) {
            return false;
        }
        self.declare_type();
        let class = qualify_type(context, part, self.details.immutable, &mut self.fix);
        self.replace(value, format!("{class}.builder()"));
        self.is_turned = true;
        true
    }

    fn declare_type(&mut self) {
        let (context, part) = (self.context, self.declarator);
        let written = parent(part).and_then(|declaration| declaration.child_by_field_name("type"));
        if let Some(written) = written.filter(|written| context.text(*written) != "var") {
            let builder = format!("{}.Builder", self.details.immutable);
            let shown = qualify_type(context, part, &builder, &mut self.fix);
            self.replace(erased_tree(written), shown);
        }
    }

    fn replace(&mut self, node: Node, text: String) {
        self.fix = std::mem::take(&mut self.fix).and(node.start_byte(), node.end_byte(), text);
    }

    fn is_named(&self, part: Node) -> bool {
        part.kind() == "identifier"
            && self.context.text(part) == self.name
            && matches!(named(self.context, part), Some(Named::Variable(found)) if found.id() == self.declarator.id())
    }

    /// Follows a use of the variable; `false` when a builder does not allow it.
    fn follow(&mut self, part: Node) -> bool {
        let Some(holder) = parent(part) else { return true };
        let is_object = holder.child_by_field_name("object") == Some(part);
        match holder.kind() {
            "method_invocation" if is_object => return appends(self.context, holder, self.details),
            "field_access" if is_object => return true,
            "return_statement" if self.is_turned => {
                self.fix = std::mem::take(&mut self.fix).insert(part.end_byte(), ".build()");
            }
            _ => {}
        }
        self.is_turned
    }
}

/// The details of the first kind of collection the method returns, or none.
fn details_of<'a>(context: &Context, method: Node) -> Option<&'a Details> {
    let kind = method
        .child_by_field_name("type")
        .and_then(|written| context.resolver.type_node(written))?;
    DETAILS.iter().find(|details| (details.matches)(context, &kind))
}

/// The fixes for a method with the values it returns, mutable ones first.
pub fn fixes(context: &Context, method: Node, values: &[Node]) -> Vec<Fix> {
    let Some(details) = details_of(context, method) else {
        return Vec::new();
    };
    let (mut simple, mut with_builders) = (Fix::new(), Fix::new());
    if !can_be_overridden(method)
        && let Some(written) = method.child_by_field_name("type")
    {
        let mut fix = Fix::new();
        let class = qualify_type(context, method, details.immutable, &mut fix);
        let fix = fix.and(
            erased_tree(written).start_byte(),
            erased_tree(written).end_byte(),
            class,
        );
        simple = simple.merged((fix).clone());
        with_builders = with_builders.merged((fix).clone());
    }
    let mut any_builder = false;
    for value in values {
        let kind = context.resolver.type_of(*value);
        if kind
            .as_ref()
            .is_some_and(|kind| under(context, kind, details.immutable))
        {
            break;
        }
        let Some(entry) = DETAILS
            .iter()
            .find(|entry| kind.as_ref().is_some_and(|kind| (entry.matches)(context, kind)))
        else {
            continue;
        };
        let built = match named(context, *value).filter(|_| value.kind() == "identifier") {
            Some(Named::Variable(declarator)) => builder_fix(context, method, declarator, entry),
            _ => None,
        };
        let plain = factory_fix(context, *value, entry).unwrap_or_else(|| copy_of(context, *value, entry));
        any_builder |= built.is_some();
        simple = simple.merged(plain.clone());
        with_builders = with_builders.merged(built.unwrap_or(plain));
    }
    if any_builder {
        vec![simple, with_builders]
    } else {
        vec![simple]
    }
}

/// Turns a call such as `Collections.emptyList()` into one of the immutable type's own factory.
fn factory_fix(context: &Context, value: Node, entry: &Details) -> Option<Fix> {
    let name = value
        .child_by_field_name("name")
        .filter(|_| value.kind() == "method_invocation")?;
    let factories = ["emptyList", "emptyMap", "emptySet", "singleton", "singletonList"];
    let call = Some(value).filter(|_| factories.contains(&context.text(name)));
    let call = context.resolver.resolve_call(call?)?;
    if !call.method.is_static || call.declaring != "java.util.Collections" {
        return None;
    }
    let mut fix = Fix::new();
    let class = qualify_type(context, value, entry.immutable, &mut fix);
    Some(fix.and(value.start_byte(), name.end_byte(), format!("{class}.of")))
}
