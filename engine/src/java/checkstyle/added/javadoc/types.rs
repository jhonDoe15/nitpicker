use super::scope::Scopes;
use super::tags::{Tag, block_tags};
use super::{Comments, Unclear, is_space};
use crate::java::checkstyle::added::module::{Message, Module, Unread};
use crate::java::checkstyle::layout::{Layout, TYPES};
use crate::java::checkstyle::report::Report;
use crate::java::checkstyle::tree::Id;
use fancy_regex::Regex;

const MISSING: Message = Message::new("type.missingTag", "Type Javadoc comment is missing {0} tag.");
const FORMAT: Message = Message::new("type.tagFormat", "Type Javadoc tag {0} must match pattern ''{1}''.");
const UNUSED: Message = Message::new("javadoc.unusedTag", "Unused {0} tag for ''{1}''.");
const UNUSED_PLAIN: Message = Message::new("javadoc.unusedTagGeneral", "Unused Javadoc tag.");
const UNKNOWN: Message = Message::new("javadoc.unknownTag", "Unknown tag ''{0}''.");
const PARAM: &str = "param";
/// The tags Checkstyle knows; those of a newer JDK are not among them.
const KNOWN: [&str; 19] = [
    "author",
    "code",
    "deprecated",
    "docRoot",
    "exception",
    "inheritDoc",
    "link",
    "linkplain",
    "literal",
    PARAM,
    "return",
    "see",
    "serial",
    "serialData",
    "serialField",
    "since",
    "throws",
    "value",
    "version",
];

/// JavadocType: the tags of a type's documentation, where it has any.
pub struct TypeTags {
    module: Module,
    scopes: Scopes,
    /// The tags an outer type needs, with the property that holds each one's format.
    formats: Vec<(&'static str, &'static str, Regex)>,
}

impl TypeTags {
    pub fn of(module: Module) -> Result<TypeTags, Unread> {
        let mut formats = Vec::new();
        for (tag, property) in [("author", "authorFormat"), ("version", "versionFormat")] {
            if let Some(format) = module.pattern(property)? {
                formats.push((tag, property, format));
            }
        }
        Ok(TypeTags {
            scopes: Scopes::of(&module)?,
            formats,
            module,
        })
    }

    pub fn find(&self, layout: &Layout, report: &mut Report) -> bool {
        let tree = layout.tree;
        let Some(comments) = Comments::of(tree.text) else {
            return false;
        };
        let types = tree.ids().filter(|id| TYPES.contains(&tree.kind(*id)));
        let mut checked = types.filter(|id| {
            self.module.visits(tree.kind(*id)) && self.scopes.hold(layout, *id) && !self.is_skipped(layout, *id)
        });
        checked.all(|id| match comments.before(layout, id) {
            Ok(Some(doc)) => {
                self.check(layout, id, &block_tags(doc), report);
                true
            }
            Ok(None) => true,
            Err(Unclear) => false,
        })
    }

    fn is_skipped(&self, layout: &Layout, id: Id) -> bool {
        let allowed = self
            .module
            .list("allowedAnnotations")
            .unwrap_or_else(|| vec!["Generated"]);
        let tree = layout.tree;
        let modifiers = tree
            .child(id, "MODIFIERS")
            .map_or(&[][..], |modifiers| tree.children(modifiers));
        modifiers
            .iter()
            .filter(|modifier| tree.kind(**modifier) == "ANNOTATION")
            .filter_map(|annotation| {
                let name = tree
                    .child(*annotation, "IDENT")
                    .or_else(|| tree.child(*annotation, "DOT"))?;
                layout.dotted(name)
            })
            .any(|name| allowed.contains(&name.as_str()))
    }

    fn check(&self, layout: &Layout, id: Id, tags: &[Tag], report: &mut Report) {
        let source = self.module.source("javadoc");
        let mut tell = |message, arguments: &[&str]| {
            layout.report_from(id, &source, self.module.message(message, arguments), report);
        };
        if layout.tree.parent_kind(id) == "COMPILATION_UNIT" {
            for (name, property, format) in &self.formats {
                let mut own = tags.iter().filter(|tag| tag.name == *name).peekable();
                let named = format!("@{name}");
                if own.peek().is_none() {
                    tell(MISSING, &[&named]);
                }
                if own.any(|tag| !format.is_match(tag.rest).unwrap_or(true)) {
                    tell(FORMAT, &[&named, self.module.text(property).unwrap_or_default()]);
                }
            }
        }
        let parameters = names_in(layout, id, "TYPE_PARAMETERS", "TYPE_PARAMETER");
        let components = names_in(layout, id, "RECORD_COMPONENTS", "RECORD_COMPONENT_DEF");
        let written = || tags.iter().filter(|tag| tag.name == PARAM).map(|tag| tag.rest);
        if !self.module.is_on("allowMissingParamTags", false) {
            for name in &parameters {
                let bracketed = format!("<{name}>");
                if !written().any(|rest| rest.starts_with(&bracketed)) {
                    tell(MISSING, &[&format!("@param {bracketed}")]);
                }
            }
            for name in &components {
                if !written().any(|rest| rest.split(' ').next() == Some(name)) {
                    tell(MISSING, &[&format!("@param {name}")]);
                }
            }
        }
        let is_known = |rest: &str| {
            [&parameters, &components]
                .iter()
                .any(|names| names.contains(&described(rest)))
        };
        for tag in tags {
            let message = match tag.name {
                PARAM if tag.rest.is_empty() => self.module.message(UNUSED_PLAIN, &[]),
                PARAM if !is_known(tag.rest) => self.module.message(UNUSED, &["@param", first_word(tag.rest)]),
                name if !tag.is_in_code && !KNOWN.contains(&name) && !self.module.is_on("allowUnknownTags", false) => {
                    self.module.message(UNKNOWN, &[name])
                }
                _ => continue,
            };
            report.at(tag.line, Some(tag.column), &source, message);
        }
    }
}

pub fn names_in<'f>(layout: &Layout<'_, 'f>, id: Id, list: &str, kind: &str) -> Vec<&'f str> {
    let tree = layout.tree;
    let listed = tree.child(id, list).map_or(&[][..], |list| tree.children(list));
    let listed = listed.iter().filter(|child| tree.kind(**child) == kind);
    listed
        .filter_map(|child| tree.child(*child, "IDENT"))
        .map(|name| tree.text(name))
        .collect()
}

fn first_word(rest: &str) -> &str {
    rest.split(is_space).next().unwrap_or_default()
}

/// The name a `@param` describes: the text between `<` and `>`, or else its first word.
fn described(rest: &str) -> &str {
    match rest.strip_prefix('<').filter(|inner| !inner.is_empty()) {
        Some(inner) => inner.split('>').next().unwrap_or_default().trim(),
        None => first_word(rest),
    }
}
