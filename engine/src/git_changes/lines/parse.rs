use super::super::run::Failure;
use regex::Regex;
use std::sync::LazyLock;

static HUNK_HEADER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\A@@ -([0-9]+)(?:,([0-9]+))? \+([0-9]+)(?:,([0-9]+))? @@").expect("regex"));

pub struct Side {
    pub start: usize,
    pub count: usize,
    pub lines: Vec<String>,
}

pub struct Hunk {
    pub base: Side,
    pub head: Side,
    pub complete: bool,
}

pub struct Section {
    pub path: String,
    pub base_path: Option<String>,
    pub added: bool,
    pub hunks: Vec<Hunk>,
}

fn ends_line(character: char) -> bool {
    matches!(character, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

fn split_before<'a>(text: &'a str, start: &str) -> Vec<&'a str> {
    let mut parts = Vec::new();
    let mut from = 0;
    let mut at = 0;
    for line in text.split_inclusive(ends_line) {
        if at > 0 && line.starts_with(start) {
            parts.push(&text[from..at]);
            from = at;
        }
        at += line.len();
    }
    parts.push(&text[from..]);
    parts
}

fn line_after<'a>(header: &'a str, marker: &str) -> Option<&'a str> {
    header.split(ends_line).find_map(|line| {
        let rest = line.strip_prefix(marker)?;
        (!rest.is_empty()).then_some(rest)
    })
}

fn target_path(target: &str) -> Result<Option<String>, Failure> {
    let unquoted = match target.starts_with('"') {
        true => serde_json::from_str::<String>(target).map_err(|problem| Failure {
            message: format!("cannot read the quoted git path {target}: {problem}"),
        })?,
        false => target.split('\t').next().unwrap_or_default().to_string(),
    };
    if unquoted == "/dev/null" {
        return Ok(None);
    }
    let stripped = unquoted.strip_prefix("a/").or_else(|| unquoted.strip_prefix("b/"));
    Ok(Some(stripped.unwrap_or(&unquoted).to_string()))
}

fn head_path(section: &str) -> Result<Option<String>, Failure> {
    line_after(section, "+++ ").map_or(Ok(None), target_path)
}

pub fn inside(diff: &str, project: &str) -> Result<String, Failure> {
    if project == "." || project.is_empty() {
        return Ok(diff.to_string());
    }
    let prefix = format!("{project}/");
    let mut kept = String::new();
    for section in split_before(diff, "diff --git ") {
        let path = head_path(section)?;
        if path.is_none_or(|path| super::normalized(&path).starts_with(&prefix)) {
            kept.push_str(section);
        }
    }
    Ok(kept)
}

pub fn sections(diff: &str) -> Result<Vec<Section>, Failure> {
    let found = split_before(diff, "diff --git ").into_iter().map(section);
    found.filter_map(Result::transpose).collect()
}

fn section(text: &str) -> Result<Option<Section>, Failure> {
    let mut parts = split_before(text, "@@ ").into_iter();
    let header = parts.next().unwrap_or_default();
    let Some(path) = head_path(header)? else {
        return Ok(None);
    };
    let base_path = line_after(header, "--- ").map_or(Ok(None), target_path)?;
    Ok(Some(Section {
        path,
        base_path,
        added: header.split(ends_line).any(|line| line.starts_with("new file mode")),
        hunks: parts.filter_map(hunk).collect(),
    }))
}

fn hunk(text: &str) -> Option<Hunk> {
    let mut lines = text.split('\n');
    let header = HUNK_HEADER.captures(lines.next()?)?;
    let number = |group: usize, fallback: usize| {
        header
            .get(group)
            .map_or(Some(fallback), |found| found.as_str().parse().ok())
    };
    let (base_start, base_count) = (number(1, 0)?, number(2, 1)?);
    let (head_start, head_count) = (number(3, 0)?, number(4, 1)?);
    let (mut removed, mut added) = (Vec::new(), Vec::new());
    for line in lines {
        if let Some(rest) = line.strip_prefix('-') {
            removed.push(rest.to_string());
        } else if let Some(rest) = line.strip_prefix('+') {
            added.push(rest.to_string());
        }
    }
    let complete = added.len() == head_count && removed.len() == base_count;
    Some(Hunk {
        base: Side {
            start: base_start,
            count: base_count,
            lines: removed,
        },
        head: Side {
            start: head_start,
            count: head_count,
            lines: added,
        },
        complete,
    })
}

#[cfg(test)]
mod tests {
    use super::sections;

    #[test]
    fn a_section_has_its_paths_and_hunks() {
        let diff = "diff --git a/a b/a\n--- a/a\n+++ b/a\t\n@@ -1 +1,2 @@\n-x\n+y\n+z\n";
        let found = sections(diff).ok().expect("sections");
        assert_eq!(
            (found[0].path.as_str(), found[0].base_path.as_deref()),
            ("a", Some("a"))
        );
        let hunk = &found[0].hunks[0];
        assert_eq!((hunk.base.count, hunk.head.count, hunk.complete), (1, 2, true));
    }

    #[test]
    fn a_line_ends_where_javascript_ends_it() {
        let diff = "diff --git a/a b/a\n+++ b/a\n@@ -1 +1 @@\n-x\n+y\u{2028}@@ -9 +9 @@\n";
        assert_eq!(sections(diff).ok().expect("sections")[0].hunks.len(), 2);
    }
}
