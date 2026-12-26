//! The replacement of `@InlineMe`, parsed the way javac's parser reads it, and the text `Inliner.match` makes of it for
//! one use: the use's receiver for `this`, its arguments for the parameters, and the imported classes as the file can
//! name them.
use super::api::{Inline, Unknown};
use super::kinds::{Kind, Parent, argument_requires_parentheses, kind_of};
use crate::engine::source::Up;
use crate::engine::source::{named_children, walk};
use crate::java::errorprone::inline_me::tree::{Event, scan};
use tree_sitter::{Node, Tree};

const BEFORE: &str = "class T { Object t = ";
const AFTER: &str = "; }";

/// Kinds the engine does not follow the way javac's `TreeScanner` does in a replacement.
const REFUSED: &[&str] = &[
    "class_body",
    "annotation",
    "marker_annotation",
    "type_pattern",
    "record_pattern",
    "switch_expression",
    "block",
    "string_template",
    "template_expression",
];

pub struct Template {
    text: String,
    tree: Tree,
    /// The replacement starts with a constructor call `this(...)` or `super(...)`, which javac reads as a call of the
    /// identifier `this` or `super`; it is parsed with a name of the same length in its place.
    delegation: Option<&'static str>,
}

/// The names that stand for `this` and `super` in a replacement that calls a constructor.
const STAND_INS: [(&str, &str); 2] = [("this", "thiz"), ("super", "supez")];

/// One javac identifier of the replacement, at offsets of the replacement.
struct Ident {
    start: usize,
    end: usize,
    name: String,
    /// The identifier is the whole replacement.
    whole: bool,
    /// Directly an argument of a call or `new`: its index, and the end of the argument before it.
    argument: Option<(usize, Option<usize>)>,
}

impl Template {
    /// The replacement as one expression; text javac would read differently, or not as one expression, is unknown.
    pub fn parse(replacement: &str) -> Result<Template, Unknown> {
        if replacement.contains("\\u") {
            return Err(Unknown);
        }
        let delegation = STAND_INS.iter().find(|(word, _)| {
            replacement
                .strip_prefix(word)
                .is_some_and(|rest| rest.trim_start().starts_with('('))
        });
        let written = delegation.map_or_else(
            || replacement.to_string(),
            |(word, stand_in)| format!("{stand_in}{}", &replacement[word.len()..]),
        );
        let text = format!("{BEFORE}{written}{AFTER}");
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_java::LANGUAGE.into())
            .map_err(|_| Unknown)?;
        let tree = parser.parse(&text, None).ok_or(Unknown)?;
        let template = Template {
            text,
            tree,
            delegation: delegation.map(|(word, _)| *word),
        };
        let root = template.root().ok_or(Unknown)?;
        let (start, end) = (root.start_byte() - BEFORE.len(), root.end_byte() - BEFORE.len());
        if !replacement[..start].trim().is_empty() || !replacement[end..].trim().is_empty() {
            return Err(Unknown);
        }
        let mut refused = template.tree.root_node().has_error();
        walk(root, |node| {
            refused |= node.is_missing() || REFUSED.contains(&node.kind());
        });
        if refused {
            return Err(Unknown);
        }
        Ok(template)
    }

    fn root(&self) -> Option<Node<'_>> {
        let class = self.tree.root_node().named_child(0)?;
        let field = class
            .child_by_field_name("body")?
            .named_children(&mut self.tree.walk())
            .find(|part| part.kind() == "field_declaration")?;
        let declarators: Vec<Node> = field
            .children_by_field_name("declarator", &mut self.tree.walk())
            .collect();
        let [declarator] = declarators[..] else { return None };
        declarator.child_by_field_name("value")
    }

    /// The javac kind of the replacement.
    pub fn kind(&self) -> Kind {
        self.root().map_or(Kind::Other, |root| kind_of(&self.text, root))
    }

    fn idents(&self) -> Vec<Ident> {
        let Some(root) = self.root() else { return Vec::new() };
        let mut found = Vec::new();
        scan(root, true, &mut |event| {
            if let Event::Ident(node) = event {
                found.push(self.ident(root, node));
            }
            true
        });
        found
    }

    fn ident(&self, root: Node, node: Node) -> Ident {
        let list = node.up().filter(|list| list.kind() == "argument_list");
        let holder = list
            .and_then(|list| list.up())
            .filter(|call| matches!(call.kind(), "method_invocation" | "object_creation_expression"));
        let argument = holder.and(list).and_then(|list| {
            let arguments: Vec<Node> = named_children(list)
                .into_iter()
                .filter(|part| !part.kind().ends_with("comment"))
                .collect();
            let at = arguments.iter().position(|part| *part == node)?;
            Some((
                at,
                at.checked_sub(1)
                    .map(|before| arguments[before].end_byte() - BEFORE.len()),
            ))
        });
        Ident {
            start: node.start_byte() - BEFORE.len(),
            end: node.end_byte() - BEFORE.len(),
            name: match self.delegation {
                Some(word) if node.start_byte() == BEFORE.len() => word.to_string(),
                _ => self.text[node.byte_range()].to_string(),
            },
            whole: node == root,
            argument,
        }
    }

    /// The method a replacement `this.name()` without arguments calls; `None` for any other replacement.
    pub fn this_call(&self) -> Option<String> {
        let root = self.root()?;
        let empty = root
            .child_by_field_name("arguments")
            .is_some_and(|list| named_children(list).iter().all(|part| part.kind().ends_with("comment")));
        let on_this = root
            .child_by_field_name("object")
            .is_some_and(|object| object.kind() == "this");
        let name = root.child_by_field_name("name")?;
        (root.kind() == "method_invocation" && empty && on_this).then(|| self.text[name.byte_range()].to_string())
    }

    /// The replacement as written, a constructor call's `this` or `super` included.
    fn replacement(&self) -> String {
        let parsed = &self.text[BEFORE.len()..self.text.len() - AFTER.len()];
        match self.delegation {
            Some(word) => format!("{word}{}", &parsed[word.len()..]),
            None => parsed.to_string(),
        }
    }
}

/// What a use gives the replacement.
pub struct Site<'s> {
    /// `receiverString`: the receiver's source, `this` or `super` for a constructor call, `new` and the class for a
    /// `new`, empty for a call without one.
    pub receiver: String,
    /// The use has a javac receiver tree.
    pub has_receiver: bool,
    /// The source of each argument, with its javac kind.
    pub arguments: Vec<(&'s str, Kind)>,
    pub around: Parent<'s>,
    pub varargs: bool,
}

/// `AppliedFix.applyReplacements`: the edits in order; two different edits of one range, overlapping edits, or an
/// edit past the end make Error Prone fail.
fn applied(text: &str, mut edits: Vec<(usize, usize, String)>) -> Result<String, Unknown> {
    edits.sort_by_key(|first| (first.0, first.1));
    edits.dedup();
    let mut out = String::new();
    let mut at = 0;
    for (start, end, replaced) in edits {
        if start < at || end > text.len() || !text.is_char_boundary(start) || !text.is_char_boundary(end) {
            return Err(Unknown);
        }
        out.push_str(&text[at..start]);
        out.push_str(&replaced);
        at = end;
    }
    out.push_str(&text[at..]);
    Ok(out)
}

/// The replacement text for the use, before the parentheses around all of it: `None` when a parameter name is
/// `arg<N>`, which Error Prone takes for a class file without names. `qualified` names each imported class at the use.
pub fn inlined(
    template: &Template,
    inline: &Inline,
    names: &[String],
    site: &Site,
    qualified: &dyn Fn(&str) -> Result<String, Unknown>,
) -> Result<Option<String>, Unknown> {
    let replacement = template.replacement();
    let replacement = replacement.as_str();
    let idents = template.idents();
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    for import in &inline.imports {
        let simple = import.rsplit('.').next().unwrap_or(import);
        let name = qualified(import)?;
        let named = idents.iter().filter(|ident| ident.name == simple);
        edits.extend(named.map(|ident| (ident.start, ident.end, name.clone())));
    }
    edits.extend(receiver_edits(replacement, &idents, site)?);
    let empty_varargs = site.varargs && site.arguments.len() + 1 == names.len();
    for (at, name) in names.iter().enumerate() {
        if super::super::inline_me::matches_arg_n(name) {
            return Ok(None);
        }
        let is_left_out = empty_varargs && at + 1 == names.len();
        let value = if is_left_out {
            String::new()
        } else {
            argument_text(site, names.len(), at)
        };
        let is_wrapped = site
            .arguments
            .get(at)
            .is_some_and(|(_, kind)| argument_requires_parentheses(*kind, site.around));
        for ident in idents.iter().filter(|ident| ident.name == *name) {
            let start = match ident.argument {
                Some((at, before)) if is_left_out && at != 0 => before.ok_or(Unknown)?,
                None if is_left_out => return Err(Unknown),
                _ => ident.start,
            };
            let is_alone = is_left_out || ident.whole || ident.argument.is_some();
            let written = if is_wrapped && !is_alone {
                format!("({value})")
            } else {
                value.clone()
            };
            edits.push((start, ident.end, written));
        }
    }
    applied(replacement, edits).map(Some)
}

/// Writes the receiver in place of `this`, or leaves `this` out when the call has none.
fn receiver_edits(replacement: &str, idents: &[Ident], site: &Site) -> Result<Vec<(usize, usize, String)>, Unknown> {
    let mut edits = Vec::new();
    let without_this = replacement.starts_with("this.") && site.has_receiver;
    if without_this {
        edits.push((0, 4, String::new()));
    }
    for ident in idents.iter().filter(|ident| ident.name == "this") {
        if site.receiver.is_empty() {
            let next = replacement[ident.end..].chars().next().ok_or(Unknown)?;
            if !next.is_ascii() {
                return Err(Unknown);
            }
            edits.push((ident.start, ident.end + 1, String::new()));
        } else if !without_this || ident.start != 0 {
            edits.push((ident.start, ident.end, site.receiver.clone()));
        }
    }
    Ok(edits)
}

/// The source for a parameter: the argument, or for the varargs parameter all its arguments joined by `, `.
fn argument_text(site: &Site, count: usize, at: usize) -> String {
    if site.varargs && at + 1 == count {
        let rest: Vec<&str> = site.arguments.iter().skip(at).map(|(text, _)| *text).collect();
        return rest.join(", ");
    }
    site.arguments.get(at).map_or_default(|(text, _)| (*text).to_string())
}
