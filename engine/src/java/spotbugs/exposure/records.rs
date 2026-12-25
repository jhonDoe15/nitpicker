//! A record component whose canonical constructor keeps the object it is given (#4126) is reported once, at the
//! constructor, and only when some construction in the run may hand it an object the caller still holds, or when the
//! run never constructs the record.
use super::super::Context;
use super::fresh::fresh;
use crate::engine::finding::Finding;
use crate::engine::source::walk;
use crate::java::helpers::arguments;
use crate::java::types::model::Type;
use crate::java::types::scope::enclosing_types;
use std::collections::HashMap;
use std::sync::Mutex;
use tree_sitter::Node;

/// The record and the place of the component in its header.
pub type Component = (String, usize);

#[derive(Default)]
pub struct Records {
    /// Per component: whether a construction seen so far may leave the caller with the object.
    sites: Mutex<HashMap<Component, bool>>,
    waiting: Mutex<Vec<(Component, Finding)>>,
}

pub fn defer(context: &Context, component: Component, finding: Finding) {
    context.recorded.borrow_mut().push((component, finding));
}

fn components(context: &Context, record: &str) -> Option<usize> {
    context
        .resolver
        .index
        .get(record)?
        .record_components
        .as_ref()
        .map(Vec::len)
}

fn variadic(context: &Context, record: &str) -> bool {
    let index = context.resolver.index;
    let components = index.get(record).and_then(|info| info.record_components.as_ref());
    matches!(components.and_then(|all| all.last()), Some(Type::Array(_)))
}

/// The record a `new`, a `this(...)` or a `::new` of the file builds.
fn built(context: &Context, node: Node) -> Option<String> {
    match node.kind() {
        "object_creation_expression" => Some(context.resolver.type_node(node.child_by_field_name("type")?)?.name()),
        "explicit_constructor_invocation" => {
            node.child_by_field_name("constructor")
                .filter(|called| called.kind() == "this")?;
            enclosing_types(context.resolver.scope, node).into_iter().next()
        }
        "method_reference" => {
            let constructs = context.text(node).ends_with("new");
            let named = node.named_child(0).filter(|_| constructs)?;
            Some(
                context
                    .resolver
                    .type_node(named)
                    .map_or_else(|| context.text(named).to_string(), |kind| kind.name()),
            )
        }
        _ => None,
    }
}

/// Every construction of a record in the file, with whether each argument leaves the caller nothing to change.
pub fn gather(context: &Context) -> Vec<(Component, bool)> {
    let mut found = Vec::new();
    if !context.wants(&["EI_EXPOSE_REP2"]) || !super::super::hardened() {
        return found;
    }
    walk(context.file.tree.root_node(), |node| {
        let Some(record) = built(context, node) else { return };
        let Some(count) = components(context, &record) else {
            return;
        };
        if node.kind() == "method_reference" {
            found.extend((0..count).map(|place| ((record.clone(), place), true)));
            return;
        }
        let given = arguments(node);
        // Elements spread into a variable arity component go into an array the compiler makes for them.
        let spread = given.len() != count && given.len() + 1 >= count && variadic(context, &record);
        if given.len() == count || spread {
            let judged = if spread { count - 1 } else { count };
            found.extend(
                given
                    .into_iter()
                    .take(judged)
                    .enumerate()
                    .map(|(place, value)| ((record.clone(), place), !fresh(context, value, node))),
            );
            found.extend((judged..count).map(|place| ((record.clone(), place), false)));
        }
    });
    found
}

impl Records {
    pub fn note(&self, sites: Vec<(Component, bool)>, waiting: Vec<(Component, Finding)>) {
        if !sites.is_empty() {
            let mut all = self.sites.lock().expect("sites");
            for (component, open) in sites {
                *all.entry(component).or_default() |= open;
            }
        }
        if !waiting.is_empty() {
            self.waiting.lock().expect("waiting").extend(waiting);
        }
    }

    pub fn settle(&self, out: &mut Vec<Finding>) {
        let sites = self.sites.lock().expect("sites");
        let waiting = self.waiting.lock().expect("waiting").drain(..).collect::<Vec<_>>();
        out.extend(
            waiting
                .into_iter()
                .filter(|(component, _)| sites.get(component).copied().unwrap_or(true))
                .map(|(_, finding)| finding),
        );
    }
}
