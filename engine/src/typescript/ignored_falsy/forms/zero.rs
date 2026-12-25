use super::Context;

const SIGNS: [&str; 9] =
    [": 0", " = 0", " === 0", " !== 0", " >= 0", " < 0", " ?? 0", "?: number = 0", ": number = 0"];

fn continues(next: char) -> bool {
    next.is_alphanumeric() || next == '_' || next == '.'
}

fn states(source: &str, name: &str, sign: &str) -> bool {
    let written = format!("{name}{sign}");
    source.match_indices(&written).any(|(at, found)| {
        let joined = source[..at].chars().next_back().is_some_and(|before| before.is_alphanumeric() || before == '_');
        !joined && !source[at + found.len()..].starts_with(continues)
    })
}

impl Context<'_, '_> {
    pub fn is_shown_as_zero(&self, names: &[&str]) -> bool {
        let source = self.nodes.semantic.source_text();
        names.iter().any(|name| SIGNS.iter().any(|sign| states(source, name, sign)))
    }
}
