//! The names through which a `? super` argument that can break its bound reaches the files of a run, for
//! `UnsafeWildcard` on the engine. Such a type gets into an expression only from a declaration: a member whose declared
//! type holds one (the member's name), a class whose supertypes hold one (the class's name: its members inherit the
//! type), an interface method that holds one (the interface's name: a lambda implements it without naming it), or a
//! type the file writes itself. Members and classes whose declarations name such a class count too, to a fixed point.
//! These are the sources' names; `ClassFileNames` holds the class files' (see `super_wildcards::class_file_names`).
mod rounds;
mod words;

pub use words::has_word;

use super::index::TypeIndex;
use super::scope::{FileScope, TYPE_DECLARATIONS};
use super::super_wildcards::{Indexed, harmless_escapes, unsafe_sites};
use crate::engine::source::{SourceFile, children, parent, walk};
use rayon::prelude::*;
use rounds::settled;
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;
use words::Sought;

/// Where an unsafe source site reaches other files from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WildcardNames {
    /// Simple names of members and classes; a file that spells none of them sees no such site from elsewhere.
    pub names: HashSet<String>,
    /// Full names of the classes whose supertypes or interface methods hold such a site, or name such a class.
    pub classes: HashSet<String>,
}

/// The names through which an unsafe `? super` argument of a class file reaches a source file; see
/// `super_wildcards::class_file_names`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClassFileNames {
    /// Simple names of members and classes.
    pub names: HashSet<String>,
    /// Static methods of interfaces by the interface's binary name past its package (`Outer$Inner`): they count only in
    /// a text that spells the name, or the part of it after any `$`.
    pub qualified: HashMap<String, HashSet<String>>,
}

impl ClassFileNames {
    pub fn is_empty(&self) -> bool {
        self.names.is_empty() && self.qualified.is_empty()
    }

    /// The names that count in a file of that text.
    pub fn in_text(&self, text: &str) -> HashSet<String> {
        let spelled = |owner: &str| {
            std::iter::once(owner)
                .chain(owner.match_indices('$').map(|(at, _)| &owner[at + 1..]))
                .any(|name| has_word(text, name))
        };
        let qualified = self
            .qualified
            .iter()
            .filter(|(owner, _)| spelled(owner))
            .flat_map(|(_, members)| members.iter());
        self.names.iter().chain(qualified).cloned().collect()
    }
}

enum Owner {
    /// Inside a body or an initializer: only its own file sees it.
    Local,
    /// Member names, and the interface that declares a method.
    Members(Vec<String>, Option<String>),
    Class(String),
}

fn text(file: &SourceFile, node: Option<Node>) -> Option<String> {
    node.map(|node| file.text_of(node).to_string())
}

/// The interface around a member, by its full name.
fn interface_of(scope: &FileScope, member: Node) -> Option<String> {
    let declaration = parent(member)
        .and_then(parent)
        .filter(|owner| owner.kind() == "interface_declaration")?;
    scope.names.get(&declaration.id()).cloned()
}

fn class_simple_name(file: &SourceFile, member: Node) -> Option<String> {
    let declaration = crate::engine::source::ancestor(member, TYPE_DECLARATIONS)?;
    text(file, declaration.child_by_field_name("name"))
}

fn declarator_names(file: &SourceFile, field: Node) -> Vec<String> {
    children(field)
        .into_iter()
        .filter(|part| part.kind() == "variable_declarator")
        .filter_map(|part| text(file, part.child_by_field_name("name")))
        .collect()
}

/// The declaration a written node belongs to, as far as other files can see it.
fn owner(file: &SourceFile, scope: &FileScope, written: Node) -> Option<Owner> {
    let mut inner = written;
    let mut component = None;
    let mut current = parent(written);
    while let Some(node) = current {
        match node.kind() {
            "block"
            | "constructor_body"
            | "lambda_expression"
            | "enum_constant"
            | "annotation_argument_list"
            | "static_initializer" => return Some(Owner::Local),
            "variable_declarator" if node.child_by_field_name("value") == Some(inner) => return Some(Owner::Local),
            "formal_parameter" => component = Some(node),
            "field_declaration" | "constant_declaration" => {
                return Some(Owner::Members(declarator_names(file, node), None));
            }
            "method_declaration" | "annotation_type_element_declaration" => {
                return Some(Owner::Members(
                    vec![text(file, node.child_by_field_name("name"))?],
                    interface_of(scope, node),
                ));
            }
            "constructor_declaration" | "compact_constructor_declaration" => {
                return Some(Owner::Members(vec![class_simple_name(file, node)?], None));
            }
            "record_declaration" if node.child_by_field_name("parameters") == Some(inner) => {
                let record = text(file, node.child_by_field_name("name"))?;
                let name = text(file, component?.child_by_field_name("name"))?;
                return Some(Owner::Members(vec![name, record], None));
            }
            kind if TYPE_DECLARATIONS.contains(&kind) => {
                return Some(Owner::Class(scope.names.get(&node.id())?.clone()));
            }
            _ => {}
        }
        inner = node;
        current = parent(node);
    }
    None
}

/// Whether a declaration, its bodies left out, spells one of the names.
fn mentions(file: &SourceFile, node: Node, names: &HashSet<String>) -> bool {
    let mut found = false;
    let mut pending = vec![node];
    while let Some(next) = pending.pop() {
        if found {
            break;
        }
        for part in children(next) {
            match part.kind() {
                "block"
                | "constructor_body"
                | "class_body"
                | "interface_body"
                | "enum_body"
                | "annotation_type_body"
                | "record_declaration_body" => {}
                "identifier" | "type_identifier" => found |= names.contains(file.text_of(part)),
                _ => pending.push(part),
            }
        }
    }
    found
}

/// One pass over a file: the classes whose headers, and the members whose declarations, spell a name of `dirty`.
fn spelled(
    file: &SourceFile,
    scope: &FileScope,
    dirty: &HashSet<String>,
    names: &mut HashSet<String>,
    classes: &mut HashSet<String>,
) {
    walk(file.tree.root_node(), |node| {
        let kind = node.kind();
        if TYPE_DECLARATIONS.contains(&kind) && mentions(file, node, dirty) {
            if let Some(name) = scope.names.get(&node.id()) {
                classes.insert(name.clone());
            }
        }
        let member = matches!(
            kind,
            "field_declaration"
                | "constant_declaration"
                | "method_declaration"
                | "constructor_declaration"
                | "annotation_type_element_declaration"
        );
        if member && mentions(file, node, dirty) {
            let inside_body =
                crate::engine::source::ancestor(node, &["block", "constructor_body", "lambda_expression"]).is_some();
            match owner(file, scope, node.child(0).unwrap_or(node)) {
                Some(Owner::Members(found, interface)) if !inside_body => {
                    names.extend(found);
                    classes.extend(interface);
                }
                _ => {}
            }
        }
    });
}

/// The text as javac reads it, its unicode escapes decoded.
pub fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(found) = text[at..].find("\\u") {
        let start = at + found;
        let slashes = bytes[..start].iter().rev().take_while(|byte| **byte == b'\\').count();
        let mut digits = start + 2;
        while bytes.get(digits) == Some(&b'u') {
            digits += 1;
        }
        let code = text
            .get(digits..digits + 4)
            .and_then(|hex| u32::from_str_radix(hex, 16).ok())
            .and_then(char::from_u32);
        match code {
            Some(character) if slashes % 2 == 0 => {
                out.push_str(&text[at..start]);
                out.push(character);
                at = digits + 4;
            }
            _ => {
                out.push_str(&text[at..start + 2]);
                at = start + 2;
            }
        }
    }
    out.push_str(&text[at..]);
    out
}

/// Whether the decoded text may hold a `? super` wildcard: a `super` after a `?`, or after a comment.
pub fn spells_wildcard(text: &str) -> bool {
    text.match_indices("super").any(|(at, _)| {
        let before = text[..at].trim_end();
        before.ends_with('?') || before.ends_with('/')
    })
}

/// Whether the text ends in a `super` that may close a wildcard's `?`.
fn ends_wildcard(text: &str) -> bool {
    text.strip_suffix("super").is_some_and(|before| {
        let before = before.trim_end();
        before.ends_with('?') || before.ends_with('/')
    })
}

/// Whether a file's unicode escapes can change what is read: those that are not plainly harmless and that spell a
/// `? super` wildcard the plain text does not show, sit in a type argument list that writes `super`, or spell one of
/// the words.
fn escapes_matter(file: &SourceFile, words: &HashSet<String>) -> bool {
    if !file.text.contains("\\u") || harmless_escapes(file) {
        return false;
    }
    let text = decoded(&file.text);
    let count = |text: &str| {
        text.match_indices("super")
            .filter(|(at, _)| ends_wildcard(&text[..at + 5]))
            .count()
    };
    if count(&text) != count(&file.text) || words.iter().any(|word| has_word(&text, word)) {
        return true;
    }
    let root = file.tree.root_node();
    file.text.match_indices("\\u").any(|(at, _)| {
        let mut node = root.descendant_for_byte_range(at, at + 2);
        while let Some(current) = node {
            if current.kind() == "type_arguments" && file.text_of(current).contains("super") {
                return true;
            }
            node = parent(current);
        }
        false
    })
}

/// The names of a run, or `None` when an unsafe site cannot be placed or a unicode escape can change what is read.
pub(super) fn collect(files: &[SourceFile], scopes: &[FileScope], index: &TypeIndex) -> Option<WildcardNames> {
    let sites = Indexed::new(index);
    let placed: Vec<Option<Vec<Owner>>> = files
        .par_iter()
        .zip(scopes)
        .map(|(file, scope)| {
            if escapes_matter(file, &HashSet::new()) {
                return None;
            }
            unsafe_sites(file, scope, index, &sites)
                .into_iter()
                .map(|site| owner(file, scope, site))
                .collect()
        })
        .collect();
    let mut found = WildcardNames::default();
    for owners in placed {
        for owner in owners? {
            match owner {
                Owner::Local => {}
                Owner::Members(names, interface) => {
                    found.names.extend(names);
                    found.classes.extend(interface);
                }
                Owner::Class(name) => {
                    found.classes.insert(name);
                }
            }
        }
    }
    settled(found, |dirty| naming(files, scopes, dirty))
}

/// What each file declares with a name of `dirty`, or `None` for one whose unicode escapes can change what is read.
fn naming(files: &[SourceFile], scopes: &[FileScope], dirty: &HashSet<String>) -> Vec<Option<WildcardNames>> {
    let sought = Sought::of(dirty);
    let one = |(file, scope): (&SourceFile, &FileScope)| {
        let mut found = WildcardNames::default();
        if escapes_matter(file, dirty) {
            return None;
        }
        if sought.any_in(&file.text) {
            spelled(file, scope, dirty, &mut found.names, &mut found.classes);
        }
        Some(found)
    };
    files.par_iter().zip(scopes).map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::{decoded, spells_wildcard};

    #[test]
    fn decodes_escapes_as_javac_reads_them() {
        assert_eq!(decoded(r"a? b\\u003f c\uuu0041"), r"a? b\\u003f cA");
        assert_eq!(decoded(r"bad \u00g1"), r"bad \u00g1");
    }

    #[test]
    fn finds_super_after_a_question_mark_or_a_comment() {
        assert!(spells_wildcard("List<?  super T>"));
        assert!(spells_wildcard("List<? /* x */ super T>"));
        assert!(!spells_wildcard("super(1); super.run();"));
    }
}
