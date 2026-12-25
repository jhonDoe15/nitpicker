//! Parts of the names that macros build: the fixed text of `[<get_ $what>]` of `paste!`, and of the first string of
//! `format_ident!("get_{}", what)` and `Ident::new(&format!("get_{what}"), span)`.
const CALLS: &[&str] = &["format_ident!", "Ident::new", "concat_idents!"];
const SHORTEST_PART: usize = 3;
/// Longer text behind a `[<` is no name but a qualified path such as `[<T as Kind>::ID, 1]`.
const LONGEST_PASTE: usize = 160;

#[derive(Default)]
pub struct Built {
    parts: Vec<String>,
    /// Whether a macro turns names into another case, such as `[<$name:snake>]`.
    pub converts: bool,
}

/// The name without what sets its writing styles apart: `get_user`, `getUser` and `GET_USER` are one.
pub fn plain(name: &str) -> String {
    name.chars()
        .filter(|letter| !matches!(letter, '_' | '-'))
        .flat_map(char::to_lowercase)
        .collect()
}

/// Whether the name has several words, so another writing style of it can be told from an ordinary word.
pub fn is_joined(name: &str) -> bool {
    let inner = name.trim_matches(['_', '-']);
    inner.contains(['_', '-'])
        || inner
            .chars()
            .zip(inner.chars().skip(1))
            .any(|(left, right)| left.is_lowercase() && right.is_uppercase())
}

impl Built {
    pub fn add(&mut self, code: &str) {
        for (at, _) in code.match_indices("[<") {
            let rest = &code[at + 2..];
            if let Some(end) = rest
                .find(">]")
                .filter(|end| *end <= LONGEST_PASTE && !rest[..*end].contains("::"))
            {
                self.add_paste(&rest[..end]);
            }
        }
        for call in CALLS {
            for (at, _) in code.match_indices(call) {
                self.add_call(&code[at + call.len()..]);
            }
        }
    }

    fn add_paste(&mut self, inside: &str) {
        for segment in inside.split_whitespace() {
            let (name, change) = segment.split_once(':').unwrap_or((segment, ""));
            self.converts |= !change.is_empty();
            if !name.starts_with(['$', '#']) {
                self.add_part(name.trim_matches('"'));
            }
        }
    }

    fn add_call(&mut self, rest: &str) {
        let Some(call) = rest.trim_start().strip_prefix('(') else {
            return;
        };
        let end = call.find(';').unwrap_or(call.len());
        let Some(text) = call[..end].split('"').nth(1) else {
            return call[..end]
                .split(|letter: char| !(letter.is_alphanumeric() || letter == '_'))
                .for_each(|word| {
                    if word.starts_with('_') || word.ends_with('_') {
                        self.add_part(word);
                    }
                });
        };
        text.split('{').enumerate().for_each(|(index, piece)| {
            let fixed = if index == 0 {
                piece
            } else {
                piece.split_once('}').map_or("", |(_, fixed)| fixed)
            };
            self.add_part(fixed);
        });
    }

    fn add_part(&mut self, part: &str) {
        if part.len() >= SHORTEST_PART {
            self.parts.push(part.to_string());
        }
    }

    pub fn join(&mut self, other: Built) {
        self.converts |= other.converts;
        self.parts.extend(other.parts);
    }

    /// Whether a macro may build the name from one of the parts and a word it is given.
    pub fn may_be(&self, name: &str) -> bool {
        let fits = |name: &str, part: &str| name.starts_with(part) || name.ends_with(part);
        self.parts
            .iter()
            .any(|part| fits(name, part) || (self.converts && fits(&plain(name), &plain(part))))
    }
}
