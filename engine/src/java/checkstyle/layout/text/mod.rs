pub mod continuation;
mod imports;

use super::Layout;
use crate::java::checkstyle::report::Report;

impl Layout<'_, '_> {
    pub fn tabs(&self, report: &mut Report) {
        for (line, start) in self.starts.iter().enumerate() {
            if let Some(tab) = self.line_text(line).find('\t') {
                let message = "Line contains a tab character.".to_string();
                self.report(start + tab, "whitespace.FileTabCharacterCheck", message, report);
            }
        }
    }
}
