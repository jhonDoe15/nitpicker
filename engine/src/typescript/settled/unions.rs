//! Unions that Prettier joins on one line. It does so with a union that is too long for the line it starts on and fits
//! on the next one, where the formatter writes one member per line.
use super::apart::{indent, is_member};

/// How many lines from the first on are members of one union; none when its last member takes several lines.
fn member_count(lines: &[&str]) -> usize {
    let own = lines.first().map_or(0, |line| indent(line));
    let end = lines.iter().position(|line| !is_member(line) || indent(line) != own);
    end.filter(|end| indent(lines[*end]) <= own).unwrap_or(0)
}

fn is_plain(line: &str) -> bool {
    line.bytes().all(|byte| matches!(byte, b' '..=b'~')) && !line.contains("//") && !line.contains("/*")
}

fn is_join_of(members: &[&str], line: &str) -> bool {
    let own = members.first().map_or(0, |member| indent(member));
    let parts: Vec<&str> = members.iter().map(|member| &member.trim()[2..]).collect();
    members.len() > 1 && indent(line) == own && line[own..] == parts.join(" | ") && is_plain(line)
}

/// Whether the line fits, but not behind the line before it.
fn needs_own_line(before: &str, line: &str, width: usize) -> bool {
    line.len() <= width && before.encode_utf16().count() + 1 + line.trim().len() > width
}

/// Whether the only difference between a text and the formatter's print of it is that some unions, which the formatter
/// writes with one member per line, stand on a single line of their own.
pub fn differs_only_in_joined(text: &str, print: &str, width: usize) -> bool {
    let print: Vec<&str> = print.split('\n').collect();
    let (mut position, mut before) = (0, "");
    for line in text.split('\n') {
        let rest = &print[position.min(print.len())..];
        let taken = if rest.first() == Some(&line) {
            1
        } else {
            let count = member_count(rest);
            let is_joined = is_join_of(&rest[..count], line) && needs_own_line(before, line, width);
            if !is_joined {
                return false;
            }
            count
        };
        position += taken;
        before = line;
    }
    position == print.len()
}

#[cfg(test)]
mod tests {
    use super::differs_only_in_joined;

    const HEAD: &str = "export type SomewhatLongName =";

    fn only_joined(text: &str, print: &str) -> bool {
        differs_only_in_joined(text, print, 40)
    }

    #[test]
    fn a_union_on_a_line_of_its_own_is_no_difference() {
        let split = format!("{HEAD}\n  | 'first'\n  | 'second';\n");
        let joined = format!("{HEAD}\n  'first' | 'second';\n");
        assert!(only_joined(&joined, &split));
        assert!(only_joined(&split, &split));
        assert!(!only_joined(
            &format!("{joined}const a = 1\n"),
            &format!("{split}const a = 1;\n")
        ));
        assert!(!only_joined(&joined, &format!("{split}const a = 1;\n")));
    }

    #[test]
    fn a_union_that_prettier_would_not_join_is_a_difference() {
        let (long, longer) = ("a".repeat(20), "b".repeat(20));
        let pairs = [
            (
                "type A =\n  'a' | 'b';\n".to_string(),
                "type A =\n  | 'a'\n  | 'b';\n".to_string(),
            ),
            (
                format!("{HEAD}\n  '{long}' | '{longer}';\n"),
                format!("{HEAD}\n  | '{long}'\n  | '{longer}';\n"),
            ),
            (
                format!("{HEAD}\n  'first' | {{\n      a: 1;\n    }};\n"),
                format!("{HEAD}\n  | 'first'\n  | {{\n      a: 1;\n    }};\n"),
            ),
            (
                format!("{HEAD}\n  'first' /* a */ | 'second';\n"),
                format!("{HEAD}\n  | 'first' /* a */\n  | 'second';\n"),
            ),
            (
                format!("{HEAD}\n  'first' | '\u{6F22}';\n"),
                format!("{HEAD}\n  | 'first'\n  | '\u{6F22}';\n"),
            ),
        ];
        for (text, print) in pairs {
            assert!(!only_joined(&text, &print), "{text}");
        }
    }
}
