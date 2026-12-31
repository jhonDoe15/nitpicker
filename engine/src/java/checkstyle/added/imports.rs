use crate::java::checkstyle::layout::Layout;
use crate::java::checkstyle::report::Report;
use crate::java::checkstyle::tree::Id;

const REDUNDANT: &str = "imports.RedundantImportCheck";
const ILLEGAL: &str = "imports.IllegalImportCheck";

impl Layout<'_, '_> {
    /// RedundantImport: a type of `java.lang` or of the file's package, or an import the file already has.
    /// IllegalImport: anything in `sun`.
    pub fn added_imports(&self, report: &mut Report) {
        let mut package = None;
        let mut types: Vec<(usize, String)> = Vec::new();
        let mut members: Vec<(usize, String)> = Vec::new();
        for id in self.tree.ids() {
            let kind = self.tree.kind(id);
            match kind {
                "PACKAGE_DEF" => package = self.named(id),
                "IMPORT" | "STATIC_IMPORT" | "MODULE_IMPORT" => {
                    let Some(path) = self.named(id) else { continue };
                    let mut tell = |check, message: String| self.report_token(id, check, &message, report);
                    if path.starts_with("sun.") {
                        tell(ILLEGAL, format!("Illegal import - {path}."));
                    }
                    if kind == "IMPORT" && is_direct_member(&path, "java.lang") {
                        tell(
                            REDUNDANT,
                            format!("Redundant import from the java.lang package - {path}."),
                        );
                    } else if kind == "IMPORT" && package.as_deref().is_some_and(|own| is_direct_member(&path, own)) {
                        tell(REDUNDANT, format!("Redundant import from the same package - {path}."));
                    }
                    let seen = if kind == "IMPORT" { &mut types } else { &mut members };
                    for (line, _) in seen.iter().filter(|(_, earlier)| *earlier == path) {
                        tell(REDUNDANT, format!("Duplicate import to line {line} - {path}."));
                    }
                    seen.push((self.first_name_line(id) + 1, path));
                }
                "OBJBLOCK" => break,
                _ => {}
            }
        }
    }

    /// The line of the first name, which may stand below the `import`.
    fn first_name_line(&self, id: Id) -> usize {
        let is_named = |child: &Id| matches!(self.tree.kind(*child), "DOT" | "IDENT");
        let path = self.tree.children(id).iter().copied().find(is_named);
        let first = std::iter::successors(path, |at| self.tree.first(*at)).last();
        self.line_of(first.unwrap_or(id))
    }

    fn named(&self, id: Id) -> Option<String> {
        let names = self.tree.children(id).iter().copied();
        self.dotted(
            names
                .into_iter()
                .find(|child| matches!(self.tree.kind(*child), "DOT" | "IDENT"))?,
        )
    }
}

fn is_direct_member(path: &str, package: &str) -> bool {
    path.strip_prefix(package)
        .and_then(|rest| rest.strip_prefix('.'))
        .is_some_and(|name| !name.contains('.'))
}
