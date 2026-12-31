use super::scan::{self, Scanned};
use super::{PASS, parsed, text_of};
use crate::typescript::context::module;
use crate::typescript::support::nodes::Nodes;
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

/// The value of the `type` attribute of a tag.
fn kind(tag: &str) -> &str {
    let attribute = tag.match_indices("type").find_map(|(at, name)| {
        let value = tag[at + name.len()..].trim_start().strip_prefix('=')?;
        tag[..at].ends_with(char::is_whitespace).then(|| value.trim_start())
    });
    let value = attribute.unwrap_or_default();
    match value.chars().next() {
        Some(quote @ ('"' | '\'')) => value[1..].split(quote).next().unwrap_or_default(),
        _ => value.split([' ', '\n', '\t', '>']).next().unwrap_or_default(),
    }
}

/// The scripts written inside an HTML page.
fn inline_scripts(page: &str) -> Vec<&str> {
    let lower = page.to_ascii_lowercase();
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(start) = lower[at..].find("<script").map(|start| start + at) {
        let Some(open) = lower[start..].find('>').map(|end| end + start + 1) else {
            break;
        };
        let end = lower[open..].find("</script").map_or(page.len(), |end| end + open);
        let kind = kind(&lower[start..open]);
        if !NOT_CODE.iter().any(|other| kind.contains(other)) && !page[open..end].trim().is_empty() {
            found.push(&page[open..end]);
        }
        at = end;
    }
    found
}

/// Reads a caller outside the listed files, which can only take functions of the project by importing them.
pub fn read(project: &Path, file: &str) -> Outside {
    let Some(text) = text_of(&project.join(file)) else {
        return Outside::default();
    };
    let ending = Path::new(file)
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let page = PAGES.contains(&ending.as_str());
    let scripts = if page {
        inline_scripts(&text)
    } else {
        vec![text.as_str()]
    };
    let mut outside = Outside::default();
    for script in scripts {
        let scanned = crate::engine::guard::file(PASS, file, || {
            let scan = |found: &crate::typescript::ParsedFile| {
                let scanned = || {
                    let nodes = Nodes::of(found.program);
                    scan::file(found, &nodes.semantic, file, false, module::of(found, file).exports)
                };
                parsed(found).map(|()| scanned())
            };
            if page || ending.is_empty() {
                crate::typescript::with_parsed_module(&format!("{file}.mjs"), script, scan)
            } else {
                crate::typescript::with_parsed(file, script, scan)
            }
        });
        if let Ok(scanned) = scanned.and_then(|scanned| scanned) {
            outside.scripts.push(scanned);
        } else {
            let (_, lost) = outside.lost.get_or_insert_with(|| (file.to_string(), String::new()));
            lost.push_str(script);
            lost.push('\n');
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
                    <script type=module src=a.js></script><script type=\"application/ld+json\">{}</script>\
                    <script id=\"json-view\" type = 'module'>shown()</script>";
        let found: Vec<&str> = inline_scripts(page).into_iter().map(str::trim).collect();
        assert_eq!(found, ["old()", "useX(4).b", "shown()"]);
    }
}
