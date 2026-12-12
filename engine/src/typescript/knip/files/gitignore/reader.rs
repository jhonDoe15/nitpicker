//! The reading itself: each gitignore file's lines added as knip adds them, the walk that finds nested ones, and the
//! removal of ignore globs that would hide an unignored path.
use super::super::paths::{dirname, join, relative};
use super::{GLOBAL_IGNORES, Ordered, Reader};
use crate::typescript::knip::picomatch::{Matcher, Options};

impl Reader<'_> {
    pub(super) fn add_file(&mut self, file: &str, base_dir: Option<&str>) -> Option<()> {
        if !self.seen_files.insert(file.to_string()) {
            return Some(());
        }
        let dir = base_dir.map_or_else(|| dirname(file), str::to_string);
        let base = relative(self.cwd, &dir);
        let ancestor = base.starts_with("..").then(|| format!("{}/", relative(&dir, self.cwd)));
        let mut ignores_for_dir = Ordered::default();
        if base.is_empty() {
            for pattern in GLOBAL_IGNORES {
                ignores_for_dir.add(pattern);
            }
        }
        let mut unignores_for_dir = Ordered::default();
        let bytes = std::fs::read(file).ok()?;
        let text = String::from_utf8(bytes).ok()?;
        let is_root = base.is_empty() || base.starts_with("..");
        for (negated, pattern) in super::convert::patterns(&text, ancestor.as_deref())? {
            if negated {
                if is_root {
                    if self.unignores.add(&pattern) {
                        unignores_for_dir.add(&pattern);
                    }
                } else if !self.unignores.has(&pattern) {
                    let unignore = join(&base, &pattern);
                    self.unignores.add(&unignore);
                    unignores_for_dir.add(&unignore);
                }
            } else if is_root {
                self.ignores.add(&pattern);
                ignores_for_dir.add(&pattern);
            } else if !self.unignores.has(&pattern) {
                let ignore = join(&base, &pattern);
                self.ignores.add(&ignore);
                ignores_for_dir.add(&ignore);
            }
        }
        let cache_dir = if ancestor.is_some() { self.cwd.to_string() } else { dir };
        match self.per_dir.iter_mut().find(|(key, _, _)| *key == cache_dir) {
            Some((_, ignores, unignores)) => {
                for pattern in &ignores_for_dir.items {
                    ignores.add(pattern);
                }
                for pattern in &unignores_for_dir.items {
                    unignores.add(pattern);
                }
            }
            None => self.per_dir.push((cache_dir, ignores_for_dir, unignores_for_dir)),
        }
        Some(())
    }

    /// fdir's walk from `cwd`: a folder's entries in the byte order Node's `readdir` sorts them in, `.gitignore` files
    /// read as they come and folders skipped when the globs read so far ignore them.
    pub(super) fn walk(&mut self, dir: &str) -> Option<()> {
        let mut entries = Vec::new();
        for entry in std::fs::read_dir(dir).ok()? {
            let entry = entry.ok()?;
            entries.push((entry.file_name().into_string().ok()?, entry.file_type().ok()?));
        }
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        let mut folders = Vec::new();
        for (name, kind) in entries {
            let path = join(dir, &name);
            if kind.is_file() || kind.is_symlink() {
                if name == ".gitignore" {
                    self.add_file(&path, None)?;
                }
            } else if kind.is_dir() {
                let relative = &path[self.cwd.len() + 1..];
                if !self.deep_filter(relative)? {
                    folders.push(path);
                }
            }
        }
        for folder in folders {
            self.walk(&folder)?;
        }
        Some(())
    }

    /// `picomatch(ignores, { ignore: unignores })` on a folder path, with the globs compiled once.
    fn deep_filter(&mut self, relative: &str) -> Option<bool> {
        let opts = Options::new(false, false);
        for pattern in &self.ignores.items[self.compiled_ignores.len()..] {
            self.compiled_ignores.push(Matcher::new(pattern, opts)?);
        }
        for pattern in &self.unignores.items[self.compiled_unignores.len()..] {
            self.compiled_unignores.push(Matcher::new(pattern, opts)?);
        }
        if !any(&self.compiled_ignores, relative)? {
            return Some(false);
        }
        Some(!any(&self.compiled_unignores, relative)?)
    }

    /// Ignore globs that would match a folder on the way to an unignored path no longer count for globs.
    pub(super) fn drop_shadowed(&mut self) -> Option<()> {
        if self.unignores.len() == 0 {
            return Some(());
        }
        let mut paths: Vec<String> = Vec::new();
        for unignore in &self.unignores.items {
            let mut path = unignore.strip_prefix("**/").unwrap_or(unignore).to_string();
            while !path.is_empty() && path != "." && path != "/" {
                if !paths.contains(&path) {
                    paths.push(path.clone());
                }
                let parent = dirname(&path);
                if parent == path {
                    break;
                }
                path = parent;
            }
        }
        let opts = Options::new(false, false);
        for (_, ignores, _) in &mut self.per_dir {
            for pattern in ignores.items.clone() {
                let matcher = crate::typescript::knip::picomatch::Matcher::new(&pattern, opts)?;
                let mut shadowed = false;
                for path in &paths {
                    if matcher.is_match(path)? {
                        shadowed = true;
                        break;
                    }
                }
                if shadowed {
                    ignores.remove(&pattern);
                }
            }
        }
        Some(())
    }
}

fn any(matchers: &[Matcher], path: &str) -> Option<bool> {
    for matcher in matchers {
        if matcher.is_match(path)? {
            return Some(true);
        }
    }
    Some(false)
}
