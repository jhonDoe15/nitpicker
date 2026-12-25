use std::collections::HashSet;

fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn is_blank(line: &str) -> bool {
    line.trim().is_empty() || line.trim_start().starts_with('#')
}

pub fn is_compose(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.contains("compose") && [".yml", ".yaml"].iter().any(|end| name.ends_with(end))
}

fn service(text: &str, at: usize) -> Option<&str> {
    let mut start = text[..at].rfind('\n').map_or(0, |end| end + 1);
    let mut depth = indent(&text[start..]);
    let mut inner = start;
    while depth > 0 && start > 0 {
        let end = start - 1;
        start = text[..end].rfind('\n').map_or(0, |end| end + 1);
        let line = &text[start..end];
        if is_blank(line) || indent(line) >= depth {
            continue;
        }
        depth = indent(line);
        if depth == 0 {
            return line.starts_with("services:").then(|| &text[inner..]);
        }
        inner = start;
    }
    None
}

pub fn is_for_other_image(text: &str, at: usize, own: &HashSet<String>) -> bool {
    let Some(service) = service(text, at) else { return false };
    let depth = indent(service);
    let block = || {
        service
            .lines()
            .skip(1)
            .take_while(|line| is_blank(line) || indent(line) > depth)
            .map(str::trim)
    };
    if block().any(|line| line.starts_with("build:")) {
        return false;
    }
    block().filter_map(|line| line.strip_prefix("image:")).any(|image| {
        let parts = image.trim().trim_matches(['"', '\'']).split(['/', ':', '$', '{', '}']);
        !parts
            .into_iter()
            .any(|part| own.contains(&part.to_ascii_lowercase().replace(['.', '-'], "")))
    })
}
