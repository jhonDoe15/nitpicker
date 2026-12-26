//! The parts that fields and methods are put together from.
use crate::java::helpers::has_modifier;
use crate::java::types::model::{Detail, Field, MethodParts, Type, flag};
use tree_sitter::Node;

/// What a method has that its source says nothing about.
pub(super) fn plain(name: &str, parameters: Vec<Type>, returns: Type) -> MethodParts {
    MethodParts {
        name: name.to_string(),
        generic_parameters: parameters.clone(),
        parameters,
        generic_returns: returns.clone(),
        returns,
        type_parameters: Vec::new(),
        type_bounds: Vec::new(),
        package_private: false,
        is_abstract: false,
        is_static: false,
        is_private: false,
        varargs: false,
        shown: String::new(),
        nullable_parameters: 0,
        flags: flag::PUBLIC,
        throws: Vec::new(),
        names: Vec::new(),
        detail: Detail {
            access: 1,
            ..Default::default()
        },
        contract: String::new(),
        starts: false,
    }
}

pub(super) fn constructor(parameters: Vec<Type>) -> MethodParts {
    plain("<init>", parameters, Type::Primitive("void"))
}

/// A field with no constant value.
pub(super) fn valueless(name: String, kind: Type, generic: Type) -> Field {
    Field {
        name,
        kind,
        generic,
        constant: None,
        number: None,
        fixed: None,
        strict: false,
        is_private: false,
        mock: false,
        annotations: Vec::new(),
        guards: Vec::new(),
        folded: None,
        null_constant: false,
        type_marks: Vec::new(),
        flags: 0,
    }
}

/// The flag when it applies.
pub(super) fn when(applies: bool, flag: u32) -> u32 {
    if applies { flag } else { 0 }
}

/// The access bits of a class file for the modifier a declaration carries.
pub(super) fn access(declaration: Node) -> u16 {
    ["public", "private", "protected"]
        .iter()
        .zip([1, 2, 4])
        .find(|(word, _)| has_modifier(declaration, word))
        .map_or(0, |(_, bit)| bit)
}
