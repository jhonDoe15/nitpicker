use crate::java::checkstyle::layout::Layout;
use crate::java::checkstyle::report::Report;
use crate::java::checkstyle::tree::Id;

const PATTERN: &str = "^([a-z][a-zA-Z0-9]*|_)$";

impl Layout<'_, '_> {
    /// LocalFinalVariableName: a final local variable or caught exception, and every resource a `try` declares.
    pub fn local_final_name(&self, id: Id, report: &mut Report) {
        let tree = self.tree;
        let is_checked = match tree.kind(id) {
            "VARIABLE_DEF" => tree.parent_kind(id) != "OBJBLOCK" && self.has_modifier(id, "FINAL"),
            "PARAMETER_DEF" => tree.parent_kind(id) == "LITERAL_CATCH" && self.has_modifier(id, "FINAL"),
            "RESOURCE" => tree.child(id, "TYPE").is_some(),
            _ => false,
        };
        let Some(name) = tree.child(id, "IDENT").filter(|_| is_checked) else {
            return;
        };
        let text = tree.text(name);
        if !is_plain(text) {
            let message = format!("Name '{text}' must match pattern '{PATTERN}'.");
            self.report_token(name, "naming.LocalFinalVariableNameCheck", &message, report);
        }
    }
}

fn is_plain(name: &str) -> bool {
    name == "_"
        || name.starts_with(|first: char| first.is_ascii_lowercase()) && name.chars().all(|c| c.is_ascii_alphanumeric())
}
