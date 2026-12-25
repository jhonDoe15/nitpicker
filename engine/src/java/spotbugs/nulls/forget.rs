//! Which fields a step makes SpotBugs forget, as measured on 4.9.8. Only fields that some code of the run stores into
//! outside constructors and initializers are forgotten (`stored_anywhere`), and a forgotten
//! field holds a value nothing is known about: a null that reaches the same place by another way is still a null on
//! some path there.
//! - A call that returns nothing, an instance call of a library method that returns a value (but `toString`,
//!   `hashCode`, `equals`), `getClass`, `clone`, and a call that does not resolve: the fields of the value it is made
//!   on (`this` for an unqualified call, `super.` or `Outer.this` of the body's own class) and of each value handed
//!   to it. A method of the run's sources that returns a value forgets nothing this way.
//! - A static call, also the one boxing a primitive argument makes: the static fields.
//! - `this(...)` and `super(...)`: the fields of `this`.
//! - A lambda or method reference: the fields of what it captures, `this` among them.
//! - A `synchronized` block: every field.
//! - A call to a method declared in the same file that stores into a field itself (not of an object it makes
//!   there): that field on every value.
//!
//! What is known of fields reached through a forgotten field ends with it.
use super::super::Context;
use super::super::fields::field_key;
use super::effects::Unit;
use crate::engine::source::{ancestor, named_children, parent, walk};
use crate::java::types::expr::Binding;
use crate::java::types::expr::Call;
use crate::java::types::model::{Type, flag};
use std::collections::HashSet;
use tree_sitter::Node;

pub enum Forget {
    Own,
    Value(usize),
    Statics,
    Everything,
    Stores(Vec<(String, String)>),
}

/// Methods returning a value whose calls still make SpotBugs forget, by name and number of parameters.
const FORGETTING: &[(&str, usize)] = &[("getClass", 0), ("clone", 0)];

/// Methods of `Object` returning a value whose calls on any value keep what is known.
const KEEPING: &[(&str, usize)] = &[("toString", 0), ("hashCode", 0), ("equals", 1)];

/// Whether a call keeps what is known of the value it is made on and of the values handed to it: one that returns a
/// value and is declared in the run's sources, is static, or is one of `KEEPING`.
pub fn keeps(context: &Context, call: Option<&Call>) -> bool {
    call.is_some_and(|call| {
        let named = (call.method.name.as_str(), call.method.parameters.len());
        let own =
            context.classes.contains_key(&call.declaring) || context.project.sources.contains_key(&call.declaring);
        !matches!(call.method.returns, Type::Primitive("void"))
            && !FORGETTING.contains(&named)
            && (own || call.method.is_static || KEEPING.contains(&named))
    })
}

/// Whether a call boxes a primitive argument, which calls a static method.
pub fn boxes(context: &Context, call: &Call, listed: &[Node]) -> bool {
    listed.iter().zip(&call.method.parameters).any(|(argument, parameter)| {
        !matches!(parameter, Type::Primitive(_))
            && matches!(context.resolver.type_of(*argument), Some(Type::Primitive(_)))
    })
}

/// Whether the expression is `Outer.this` naming the class the body belongs to.
pub fn outer_this(context: &Context, object: Node, class: &str) -> bool {
    let object = super::paths::strip(object);
    object.kind() == "field_access"
        && object
            .child_by_field_name("field")
            .is_some_and(|field| field.kind() == "this")
        && context
            .resolver
            .type_of(object)
            .is_some_and(|kind| kind.erased().name() == class)
}

pub enum Captured<'a> {
    Own,
    Value(Node<'a>),
}

/// What a lambda or a method reference captures: `this`, or the variables it reads.
pub fn captured<'a>(context: &Context<'a>, step: Node<'a>, class: &str) -> Vec<Captured<'a>> {
    let mut found = Vec::new();
    if step.kind() == "method_reference" {
        let Some(object) = step.named_child(0) else {
            return found;
        };
        match object.kind() {
            "this" | "super" => found.push(Captured::Own),
            _ if outer_this(context, object, class) => found.push(Captured::Own),
            "identifier"
                if matches!(
                    context.resolver.binding(object, context.text(object)),
                    Some(Binding::Local(_))
                ) =>
            {
                found.push(Captured::Value(object))
            }
            _ => {}
        }
        return found;
    }
    let Some(body) = step.child_by_field_name("body") else {
        return found;
    };
    let mut own = false;
    walk(body, |node| match node.kind() {
        "this" | "super" => own = true,
        "identifier" => {
            let field = parent(node).is_some_and(|above| {
                above.kind() == "field_access" && above.child_by_field_name("field") == Some(node)
            });
            let called = parent(node).is_some_and(|above| {
                above.kind() == "method_invocation" && above.child_by_field_name("name") == Some(node)
            });
            if called {
                let call = parent(node).filter(|above| above.child_by_field_name("object").is_none());
                own |= call
                    .and_then(|call| context.resolver.resolve_call(call))
                    .is_some_and(|call| !call.method.is_static);
            } else if !field {
                match context.resolver.binding(node, context.text(node)) {
                    Some(Binding::Field(_, _, declared)) => own |= declared.flags & flag::STATIC == 0,
                    Some(Binding::Local(_)) if !declared_inside(context, node, step) => {
                        found.push(Captured::Value(node))
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    });
    if own {
        found.push(Captured::Own);
    }
    found
}

/// Whether a variable read in a lambda is declared inside it.
fn declared_inside(context: &Context, usage: Node, lambda: Node) -> bool {
    let name = context.text(usage);
    let mut inside = false;
    walk(lambda, |node| {
        let declared = match node.kind() {
            "variable_declarator" | "formal_parameter" | "catch_formal_parameter" | "enhanced_for_statement" => {
                node.child_by_field_name("name")
            }
            "identifier" if parent(node) == Some(lambda) => Some(node),
            _ => None,
        };
        inside |= declared.is_some_and(|declared| context.text(declared) == name);
        if parent(node).is_some_and(|above| above.kind() == "inferred_parameters") && node.kind() == "identifier" {
            inside |= context.text(node) == name;
        }
    });
    inside
}

/// The fields the body of a method declared in the same file stores into, outside lambdas and nested classes.
pub fn stores(context: &Context, call: &Call) -> Vec<(String, String)> {
    let Some(class) = context.classes.get(&call.declaring) else {
        return Vec::new();
    };
    let members = class
        .child_by_field_name("body")
        .map(named_children)
        .unwrap_or_default();
    let declared = members.into_iter().find(|member| {
        member.kind() == "method_declaration"
            && member
                .child_by_field_name("name")
                .is_some_and(|name| context.text(name) == call.method.name)
            && member.child_by_field_name("parameters").is_some_and(|list| {
                named_children(list)
                    .iter()
                    .filter(|part| matches!(part.kind(), "formal_parameter" | "spread_parameter"))
                    .count()
                    == call.method.parameters.len()
            })
    });
    let Some(code) = declared.and_then(|declared| declared.child_by_field_name("body")) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    walk(code, |node| {
        let target = match node.kind() {
            "assignment_expression" => node.child_by_field_name("left"),
            "update_expression" => named_children(node).into_iter().next(),
            _ => None,
        };
        let nested = ancestor(node, &["lambda_expression", "class_body"])
            .is_some_and(|around| around.start_byte() > code.start_byte());
        let target = target.map(crate::java::types::expr::unwrap);
        let made = target
            .and_then(|target| target.child_by_field_name("object"))
            .is_some_and(|object| super::paths::strip(object).kind() == "object_creation_expression");
        if let Some(key) = target
            .filter(|_| !nested && !made)
            .and_then(|target| field_key(context, target))
        {
            found.push(key);
        }
    });
    found
}

impl Unit<'_, '_> {
    /// The paths a step forgets, with the paths reached through them.
    pub fn forgotten(&self, forget: &Forget) -> (Vec<usize>, Vec<usize>) {
        let context = self.finder.context;
        let rewritten = &super::super::stored_anywhere::stores(context.project, context.elsewhere).rewritten;
        let paths = &self.finder.all;
        let changed = |path: usize| {
            let path = &paths[path];
            path.field
                && !path.volatile
                && (rewritten.contains(&(path.owner.clone(), field_name(path)))
                    || rewritten.contains(&("?".to_string(), field_name(path))))
        };
        let under = |base: &str, path: usize| {
            paths[path]
                .key
                .strip_prefix(base)
                .and_then(|rest| rest.strip_prefix('.'))
                .is_some_and(|rest| !rest.contains('.'))
        };
        let hit: Vec<usize> = (0..paths.len())
            .filter(|path| changed(*path))
            .filter(|path| match forget {
                Forget::Own => under("this", *path),
                Forget::Value(base) => under(&paths[*base].key, *path),
                Forget::Statics => paths[*path].static_field,
                Forget::Everything => true,
                Forget::Stores(keys) => keys
                    .iter()
                    .any(|(owner, name)| *name == field_name(&paths[*path]) && *owner == paths[*path].owner),
            })
            .collect();
        let mut reached: HashSet<usize> = HashSet::new();
        for path in &hit {
            reached.extend(
                self.dependents[*path]
                    .iter()
                    .copied()
                    .filter(|dependent| !hit.contains(dependent)),
            );
        }
        (hit, reached.into_iter().collect())
    }
}

fn field_name(path: &super::paths::Path) -> String {
    path.key.rsplit('.').next().unwrap_or_default().to_string()
}
