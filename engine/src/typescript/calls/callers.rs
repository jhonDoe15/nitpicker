use std::path::Path;

fn attribute(tag: &str, name: &str) -> bool {
    tag.split(|c: char| c.is_whitespace() || c == '=' || c == '"' || c == '\'').any(|word| word == name)
}

/// The text of the module scripts written inside an HTML page.
fn module_scripts(page: &str) -> String {
    let lower = page.to_ascii_lowercase();
    let mut found = String::new();
    let mut at = 0;
    while let Some(start) = lower[at..].find("<script").map(|start| start + at) {
        let Some(open) = lower[start..].find('>').map(|end| end + start + 1) else { break };
        let end = lower[open..].find("</script").map_or(page.len(), |end| end + open);
        if attribute(&lower[start..open - 1], "module") {
            found.push_str(&page[open..end]);
            found.push('\n');
        }
        at = end;
    }
    found
}

/// A caller outside the listed files with the text that may name a function.
pub fn searched(project: &Path, file: &str) -> Option<(String, String)> {
    let text = std::fs::read(project.join(file)).ok()?;
    let text = String::from_utf8_lossy(&text).into_owned();
    let page = file.ends_with(".html") || file.ends_with(".htm");
    let text = if page { module_scripts(&text) } else { text };
    (!text.trim().is_empty()).then(|| (file.to_string(), text))
}

#[cfg(test)]
mod tests {
    use super::module_scripts;

    #[test]
    fn reads_only_inline_module_scripts() {
        let page = "<p>useX</p><script>old()</script>\n<SCRIPT defer type='module'>\nuseX(4).b\n</SCRIPT><script type=module src=a.js></script>";
        assert_eq!(module_scripts(page).trim(), "useX(4).b");
    }
}
