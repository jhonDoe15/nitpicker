//! RI_REDUNDANT_INTERFACES rebuilt from what SpotBugs 4.9.8 reports on test code: a class or enum whose
//! `implements` clause names an interface its superclass (not `Object`) already has, directly or through other
//! interfaces or superclasses. `Serializable` is not reported. Priority 3, once per class, on its first line; the
//! SARIF place is the one such interface whose name sorts last, with the package of the file after a `|`.
use super::super::classes::lines;
use super::super::{Context, names, place};
use tree_sitter::Node;

pub const PATTERN: &str = "RI_REDUNDANT_INTERFACES";
const OBJECT: &str = "java.lang.Object";
const SERIALIZABLE: &str = "java.io.Serializable";

pub fn check(context: &Context, own: &str, class: Node) {
    if !context.wants(&[PATTERN]) || !matches!(class.kind(), "class_declaration" | "enum_declaration") {
        return;
    }
    let index = context.resolver.index;
    let Some(info) = index.get(own) else { return };
    let Some(above) = info.superclass.as_deref().filter(|above| *above != OBJECT) else {
        return;
    };
    let lineage = index.lineage_seen(above);
    let inherited =
        |listed: &&String| listed.as_str() != SERIALIZABLE && lineage.iter().any(|ancestor| ancestor == *listed);
    let redundant = info.interfaces.iter().filter(inherited).max();
    let Some(redundant) = redundant else { return };
    let Some(body) = class.child_by_field_name("body") else {
        return;
    };
    let members = place::members(body);
    let line = lines::class_first(context, own, class, &members).unwrap_or_else(|| context.line(class));
    let binary = names::binary(context, own);
    let message = format!("Class {binary} implements same interface as superclass");
    let interface = format!(
        "type:{}|{}",
        names::binary(context, redundant),
        context.resolver.scope.package
    );
    context.report_listed(PATTERN, class, line, message, interface, 3, vec![binary]);
}
