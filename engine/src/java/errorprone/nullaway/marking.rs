//! RequireExplicitNullMarking (NullAway 0.14.2, MIT licence, Copyright (c) 2017 Uber Technologies, Inc.): a top-level
//! class needs `@NullMarked` or `@NullUnmarked` on itself, its package or its module.
use super::Context;
use crate::engine::source::Up;
use crate::java::errorprone::nodes::class_position;
use crate::java::types::model::flag;
use tree_sitter::Node;

const MARKS: u32 = flag::NULL_MARKED | flag::NULL_UNMARKED;
const MESSAGE: &str = "Top-level classes must either be directly annotated with @NullMarked/@NullUnmarked, be in a package that is explicitly @NullMarked/@NullUnmarked, or be in a module that is explicitly @NullMarked.";

pub fn require_explicit_null_marking(context: &Context, node: Node) {
    let top_level = matches!(
        node.kind(),
        "class_declaration"
            | "interface_declaration"
            | "enum_declaration"
            | "record_declaration"
            | "annotation_type_declaration"
    ) && node.up().is_some_and(|parent| parent.kind() == "program");
    if !top_level || context.resolver.marks(node) & MARKS != 0 || context.resolver.index.module_flags & MARKS != 0 {
        return;
    }
    let package = context.resolver.scope.package.as_str();
    let on_package = context
        .resolver
        .index
        .get(&format!("{package}.package-info"))
        .map_or(0, |info| info.flags);
    if on_package & MARKS == 0 {
        context.report("RequireExplicitNullMarking", node, class_position(node), MESSAGE);
    }
}
