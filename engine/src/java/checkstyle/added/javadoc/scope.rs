//! How visible a declaration is, taking the types around it into account.
use crate::java::checkstyle::added::module::{Module, Unread};
use crate::java::checkstyle::layout::Layout;
use crate::java::checkstyle::tree::Id;

const TYPES: &[&str] = &["CLASS_DEF", "INTERFACE_DEF", "ANNOTATION_DEF", "ENUM_DEF", "RECORD_DEF"];
const NAMES: [&str; 6] = ["nothing", "public", "protected", "package", "private", "anoninner"];
const PUBLIC: usize = 1;
const PROTECTED: usize = 2;
const PACKAGE: usize = 3;
const PRIVATE: usize = 4;
const ANONYMOUS: usize = 5;

/// The declarations a module checks: at least as visible as `scope`, and less than `excludeScope`.
pub struct Scopes {
    widest: usize,
    excluded: usize,
}

impl Scopes {
    pub fn of(module: &Module) -> Result<Scopes, Unread> {
        let read = |property, otherwise| {
            module.text(property).map_or(Ok(otherwise), |written| {
                let written = written.trim().to_ascii_lowercase();
                NAMES.iter().position(|name| *name == written).ok_or(Unread)
            })
        };
        Ok(Scopes {
            widest: read("scope", PRIVATE)?,
            excluded: read("excludeScope", 0)?,
        })
    }

    pub fn hold(&self, layout: &Layout, id: Id) -> bool {
        let scope = above(layout, id).fold(own(layout, id), |scope, above| match layout.tree.kind(above) {
            "LITERAL_NEW" => ANONYMOUS,
            kind if TYPES.contains(&kind) => scope.max(own(layout, above)),
            _ => scope,
        });
        scope <= self.widest && scope > self.excluded
    }
}

pub fn is_type(kind: &str) -> bool {
    TYPES.contains(&kind)
}

/// Whether a declaration stands inside a body of statements.
pub fn is_in_code(layout: &Layout, id: Id) -> bool {
    above(layout, id).any(|above| layout.tree.kind(above) == "SLIST")
}

fn above(layout: &Layout, id: Id) -> impl Iterator<Item = Id> {
    std::iter::successors(layout.tree.parent(id), |above| layout.tree.parent(*above))
}

fn own(layout: &Layout, id: Id) -> usize {
    let tree = layout.tree;
    let body = above(layout, id).find(|above| tree.kind(*above) == "OBJBLOCK");
    let holder = body.map_or("", |body| tree.parent_kind(body));
    let is_open = matches!(holder, "INTERFACE_DEF" | "ANNOTATION_DEF") || tree.kind(id) == "ENUM_CONSTANT_DEF";
    if layout.has_modifier(id, "LITERAL_PRIVATE") || holder == "ENUM_DEF" && tree.kind(id) == "CTOR_DEF" {
        PRIVATE
    } else if layout.has_modifier(id, "LITERAL_PROTECTED") {
        PROTECTED
    } else if is_open || layout.has_modifier(id, "LITERAL_PUBLIC") {
        PUBLIC
    } else {
        PACKAGE
    }
}
