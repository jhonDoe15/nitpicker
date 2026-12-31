//! A glob against a path as Node's `path.matchesGlob` compares them: folder by folder, with `{a,b}` spelled out first.
//! `**` takes any folders but hidden ones, and `a/**` takes what is in `a`, not `a` itself.
use crate::typescript::knip::picomatch::{Matcher, Options};

const ANY_FOLDERS: &str = "**";

enum Segment {
    Folders,
    Named(Matcher),
    /// One that is read as it stands.
    Literal(String),
}

impl Segment {
    fn of(text: &str) -> Segment {
        if text == ANY_FOLDERS {
            return Segment::Folders;
        }
        let is_plain = text.starts_with('!') && !text.starts_with("!(");
        let glob = if is_plain {
            format!("\\{text}")
        } else {
            text.to_string()
        };
        Matcher::new(&glob, Options::new(false, false))
            .map_or_else(|| Segment::Literal(text.to_string()), Segment::Named)
    }

    fn takes(&self, name: &str) -> bool {
        match self {
            Segment::Folders => !name.starts_with('.'),
            Segment::Named(matcher) => matcher.is_match(name) == Some(true),
            Segment::Literal(text) => text == name,
        }
    }
}

/// The text around the first `{…}` with a comma of its own, and what stands between its commas.
fn choice(glob: &str) -> Option<(&str, Vec<&str>, &str)> {
    let closed = |open: usize| {
        let mut options = Vec::new();
        let (mut depth, mut start) = (0, open + 1);
        for (at, character) in glob[open..].char_indices() {
            let at = open + at;
            match character {
                '{' => depth += 1,
                ',' if depth == 1 => {
                    options.push(&glob[start..at]);
                    start = at + 1;
                }
                '}' if depth == 1 => {
                    options.push(&glob[start..at]);
                    return (options.len() > 1).then_some((&glob[..open], options, &glob[at + 1..]));
                }
                '}' => depth -= 1,
                _ => {}
            }
        }
        None
    };
    glob.match_indices('{').find_map(|(open, _)| closed(open))
}

fn spelled_out(glob: &str) -> Vec<String> {
    match choice(glob) {
        None => vec![glob.to_string()],
        Some((before, options, after)) => (options.iter())
            .flat_map(|option| spelled_out(&format!("{before}{option}{after}")))
            .collect(),
    }
}

fn takes(glob: &[Segment], path: &[&str]) -> bool {
    let Some((first, rest)) = glob.split_first() else {
        return path.is_empty();
    };
    if !matches!(first, Segment::Folders) {
        return (path.split_first()).is_some_and(|(name, below)| first.takes(name) && takes(rest, below));
    }
    if rest.is_empty() {
        return !path.is_empty() && path.iter().all(|name| first.takes(name));
    }
    let skipped = path.iter().take_while(|name| first.takes(name)).count();
    (0..=skipped).any(|count| takes(rest, &path[count..]))
}

pub struct Glob(Vec<Vec<Segment>>);

impl Glob {
    pub fn new(glob: &str) -> Glob {
        let segments = |glob: &String| {
            let names = glob.split('/').enumerate();
            let names = names.filter(|(at, name)| *at == 0 || !name.is_empty());
            names.map(|(_, name)| Segment::of(name)).collect()
        };
        Glob(spelled_out(glob).iter().map(segments).collect())
    }

    pub fn is_match(&self, path: &str) -> bool {
        let path: Vec<&str> = path.split('/').collect();
        self.0.iter().any(|glob| takes(glob, &path))
    }
}
