//! `converted-trees.mts`: a walk over a tree the project built itself, which holds no parser error nodes.
use super::{grammar_packages_in_source, is_tree_sitter_binding};
use crate::typescript::rules::signatures::name_of;
use crate::typescript::rules::support::declared::Module;
use crate::typescript::rules::support::declared::types::{DeclaredType, declared_type_of};
use crate::typescript::rules::support::view::Node;

const PARSER_NODE_MEMBERS: [&str; 17] = [
    "child",
    "childCount",
    "firstChild",
    "namedChild",
    "namedChildCount",
    "nextSibling",
    "text",
    "childForFieldName",
    "descendantsOfType",
    "endIndex",
    "endPosition",
    "hasError",
    "isError",
    "isMissing",
    "namedChildren",
    "startIndex",
    "startPosition",
];

pub fn reads_converted_tree(module: Module, walk: Node) -> bool {
    let (Some(object), Some(list)) = (walk.node("object"), name_of(walk.node("property"))) else {
        return false;
    };
    match declared_type_of(module, object) {
        None => false,
        Some(DeclaredType::Library(name)) => {
            !is_tree_sitter_binding(&name) && grammar_packages_in_source(&name).is_empty()
        }
        Some(DeclaredType::Members(members)) => {
            let parser = members.iter().any(|member| {
                PARSER_NODE_MEMBERS.contains(&member.name.as_str()) || (member.name == "type" && member.is_string)
            });
            !parser && members.iter().any(|member| member.name == list)
        }
    }
}
