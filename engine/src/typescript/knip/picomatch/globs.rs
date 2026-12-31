//! Many globs asked about one path, indexed by the folder they start with: a glob that starts with a plain folder name
//! can only match a path that starts with the same one.
use super::Matcher;
use rustc_hash::FxHashMap;

#[derive(Default)]
pub struct Globs {
    by_folder: FxHashMap<String, Vec<Matcher>>,
    others: Vec<Matcher>,
    len: usize,
}

/// The first folder of every path that the glob matches, when the glob spells it out. A dot after the first character
/// does not count as spelled out: picomatch leaves it matching any character in some globs.
fn folder_of(glob: &str) -> Option<&str> {
    let (folder, _) = glob.split_once('/')?;
    let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-');
    let is_name = !matches!(folder, "" | ".") && folder.bytes().all(is_plain) && !folder[1..].contains('.');
    (is_name && !glob.contains('|')).then_some(folder)
}

impl Globs {
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn push(&mut self, matcher: Matcher) {
        self.len += 1;
        match folder_of(matcher.glob()) {
            Some(folder) => self.by_folder.entry(folder.to_string()).or_default().push(matcher),
            None => self.others.push(matcher),
        }
    }

    /// Whether any glob matches, `None` when one that may cannot be answered.
    pub fn any(&self, path: &str) -> Option<bool> {
        let folder = path.split_once('/').map_or(path, |(folder, _)| folder);
        for matcher in self.by_folder.get(folder).into_iter().flatten().chain(&self.others) {
            if matcher.is_match(path)? {
                return Some(true);
            }
        }
        Some(false)
    }
}

impl FromIterator<Matcher> for Globs {
    fn from_iter<T: IntoIterator<Item = Matcher>>(matchers: T) -> Globs {
        let mut globs = Globs::default();
        for matcher in matchers {
            globs.push(matcher);
        }
        globs
    }
}
