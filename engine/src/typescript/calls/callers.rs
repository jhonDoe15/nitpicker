use super::scan::{self, Scanned};
use super::{PASS, parsed};
use std::path::Path;

/// Endings of pages and page templates.
const PAGES: [&str; 9] = ["html", "htm", "xhtml", "php", "ejs", "hbs", "njk", "erb", "twig"];
/// Kinds of script element that hold data or markup instead of code.
const NOT_CODE: [&str; 5] = ["json", "importmap", "speculationrules", "template", "text/x-"];

/// What a file outside the listed ones says: its scripts, and its text when one of them could not be parsed.
#[derive(Default)]
pub struct Outside {
    pub scripts: Vec<Scanned>,
    pub lost: Option<(String, String)>,
}

/// The scripts written inside an HTML page.
fn inline_scripts(page: &str) -> Vec<&str> {
    let lower = page.to_ascii_lowercase();
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(start) = lower[at..].find("<script").map(|start| start + at) {
        let Some(open) = lower[start..].find('>').map(|end| end + start + 1) else { break };
        let end = lower[open..].find("</script").map_or(page.len(), |end| end + open);
        let tag = &lower[start..open];
        if !NOT_CODE.iter().any(|kind| tag.contains(kind)) && !page[open..end].trim().is_empty() {
            found.push(&page[open..end]);
        }
        at = end;
    }
    found
}

/// Reads a caller outside the listed files, which can only take functions of the project by importing them.
pub fn read(project: &Path, file: &str) -> Outside {
    let Ok(bytes) = std::fs::read(project.join(file)) else { return Outside::default() };
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let page = file.rsplit_once('.').is_some_and(|(_, ending)| PAGES.contains(&ending));
    let scripts = if page { inline_scripts(&text) } else { vec![text.as_str()] };
    let mut outside = Outside::default();
    for script in scripts {
        let scanned = crate::engine::guard::file(PASS, file, || {
            let scan = |found: &crate::typescript::ParsedFile| parsed(found).map(|()| scan::file(found, file, false));
            if page {
                crate::typescript::with_parsed_module(&format!("{file}.mjs"), script, scan)
            } else {
                crate::typescript::with_parsed(file, script, scan)
            }
        });
        match scanned.and_then(|scanned| scanned) {
            Ok(scanned) => outside.scripts.push(scanned),
            Err(_) => {
                let (_, lost) = outside.lost.get_or_insert_with(|| (file.to_string(), String::new()));
                lost.push_str(script);
                lost.push('\n');
            }
        }
    }
    outside
}

#[cfg(test)]
mod tests {
    use super::inline_scripts;

    #[test]
    fn reads_only_inline_code() {
        let page = "<p>useX</p><script>old()</script>\n<SCRIPT defer type='module'>\nuseX(4).b\n</SCRIPT>\
                    <script type=module src=a.js></script><script type=\"application/ld+json\">{}</script>";
        let found: Vec<&str> = inline_scripts(page).into_iter().map(str::trim).collect();
        assert_eq!(found, ["old()", "useX(4).b"]);
    }
}
