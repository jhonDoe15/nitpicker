//! The one list of each code role: what a framework fills or what a test runner skips, so a rule does not mistake
//! that code for code the project writes and calls itself. Rules ask these lists through `pmd/xpath/facts/role.rs`.
use super::lifecycle;
use crate::engine::source::{SourceFile, read_source, walk};
use rayon::prelude::*;
use std::collections::HashSet;
use std::path::Path;
use tree_sitter::Node;

const SETTERS: &[&str] = &["setField", "writeField", "setInternalState"];

pub fn test_writes(files: &[SourceFile]) -> HashSet<String> {
    files
        .par_iter()
        .filter(|file| is_test_path(&file.path))
        .flat_map_iter(names_written)
        .collect()
}

fn is_test_path(path: &str) -> bool {
    path.split(['/', '\\'])
        .collect::<Vec<_>>()
        .windows(2)
        .any(|pair| pair[0] == "src" && pair[1] == "test")
}

fn names_written(file: &SourceFile) -> Vec<String> {
    let Some((text, _)) = read_source(Path::new(&file.path), None) else {
        return Vec::new();
    };
    if !SETTERS.iter().any(|setter| text.contains(setter)) {
        return Vec::new();
    }
    let mut parser = tree_sitter::Parser::new();
    if parser.set_language(&tree_sitter_java::LANGUAGE.into()).is_err() {
        return Vec::new();
    }
    let Some(tree) = parser.parse(&text, None) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    walk(tree.root_node(), |node| {
        if node.kind() == "method_invocation" {
            found.extend(written_name(&text, node));
        }
    });
    found
}

fn written_name(text: &str, call: Node) -> Option<String> {
    let method = call.child_by_field_name("name")?;
    if !SETTERS.contains(&&text[method.byte_range()]) {
        return None;
    }
    let arguments = call.child_by_field_name("arguments")?;
    let literal = |index: u32| {
        arguments
            .named_child(index)
            .filter(|argument| argument.kind() == "string_literal")
    };
    let field = literal(1).or_else(|| {
        if arguments.named_child_count() == 4 {
            literal(2)
        } else {
            None
        }
    })?;
    text[field.byte_range()]
        .strip_prefix('"')?
        .strip_suffix('"')
        .map(str::to_string)
}

/// Stereotypes whose class the container builds through its constructor, so the constructor's parameters are
/// injection points. An annotation that carries one of them counts too, when the class path has it.
pub const STEREOTYPES: &[&str] = &[
    "org.springframework.stereotype.Component",
    "org.springframework.stereotype.Service",
    "org.springframework.stereotype.Repository",
    "org.springframework.stereotype.Controller",
    "org.springframework.web.bind.annotation.RestController",
    "org.springframework.web.bind.annotation.ControllerAdvice",
    "org.springframework.web.bind.annotation.RestControllerAdvice",
    "org.springframework.context.annotation.Configuration",
    "org.springframework.boot.autoconfigure.AutoConfiguration",
    "org.springframework.boot.SpringBootConfiguration",
    "org.springframework.boot.test.context.TestConfiguration",
    "jakarta.inject.Named",
    "javax.inject.Named",
];

/// Annotations on a method or constructor whose every parameter the container fills.
pub const INJECTING_METHODS: &[&str] = &[
    lifecycle::BEAN,
    "org.springframework.beans.factory.annotation.Autowired",
    "jakarta.inject.Inject",
    "javax.inject.Inject",
];

/// Annotations on a parameter that tell the container which value to put there.
pub const INJECTED_PARAMETERS: &[&str] = &[
    "org.springframework.beans.factory.annotation.Value",
    "org.springframework.beans.factory.annotation.Qualifier",
    "org.springframework.beans.factory.annotation.Autowired",
    "jakarta.inject.Named",
    "javax.inject.Named",
];

/// Classes that configure a container instead of holding tests: a test runner never runs them as a test class.
pub const CONFIGURATIONS: &[&str] = &[
    "org.springframework.context.annotation.Configuration",
    "org.springframework.boot.test.context.TestConfiguration",
    "org.springframework.boot.SpringBootConfiguration",
    "org.springframework.boot.autoconfigure.AutoConfiguration",
];
