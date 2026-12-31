use crate::java::checkstyle::added::module::{Message, Module, Unread, compiled};
use crate::java::checkstyle::layout::Layout;
use crate::java::checkstyle::report::Report;
use crate::java::checkstyle::tree::Id;
use fancy_regex::Regex;

const FORMAT: &str = "^([a-z][a-zA-Z0-9]*|_)$";
const INVALID: Message = Message::new("name.invalidPattern", "Name ''{0}'' must match pattern ''{1}''.");

/// LocalFinalVariableName: a final local variable or caught exception, and every resource a `try` declares.
pub struct LocalNames {
    module: Module,
    format: Regex,
}

impl LocalNames {
    pub fn of(module: Module) -> Result<LocalNames, Unread> {
        let format = compiled(module.text("format").unwrap_or(FORMAT))?;
        Ok(LocalNames { module, format })
    }

    pub fn find(&self, layout: &Layout, report: &mut Report) {
        let tree = layout.tree;
        let source = self.module.source("naming");
        for id in tree.ids().filter(|id| is_checked(layout, *id)) {
            let Some(name) = tree.child(id, "IDENT").filter(|_| self.module.visits(tree.kind(id))) else {
                continue;
            };
            let text = tree.text(name);
            if !self.format.is_match(text).unwrap_or(true) {
                let format = self.module.text("format").unwrap_or(FORMAT);
                layout.report_from(name, &source, self.module.message(INVALID, &[text, format]), report);
            }
        }
    }
}

fn is_checked(layout: &Layout, id: Id) -> bool {
    let tree = layout.tree;
    match tree.kind(id) {
        "VARIABLE_DEF" => tree.parent_kind(id) != "OBJBLOCK" && layout.has_modifier(id, "FINAL"),
        "PARAMETER_DEF" => tree.parent_kind(id) == "LITERAL_CATCH" && layout.has_modifier(id, "FINAL"),
        "RESOURCE" => tree.child(id, "TYPE").is_some(),
        _ => false,
    }
}
