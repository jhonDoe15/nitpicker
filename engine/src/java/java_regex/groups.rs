//! What opens a group: its kind and the flags written in it.
use super::{Flags, Reader};

impl Reader<'_> {
    /// A group opening after `(`: flags change the fold of the group they are in, or of their own `(?i:` group.
    pub fn group(&mut self) -> Option<()> {
        let flags = self.flags();
        if !self.rest.starts_with('?') {
            self.flags.push(flags);
            self.out.push('(');
            return Some(());
        }
        let openings = ["?:", "?=", "?!", "?<=", "?<!", "?>"];
        if let Some(opening) = openings.iter().find(|opening| self.rest.starts_with(**opening)) {
            self.rest = &self.rest[opening.len()..];
            self.flags.push(flags);
            self.out.push('(');
            self.out.push_str(opening);
            return Some(());
        }
        let end = self.rest.find([')', ':'])?;
        let (written, after) = self.rest[1..].split_at(end - 1);
        let flags = read_flags(written, flags, self.has_lines)?;
        self.rest = &after[1..];
        if after.starts_with(':') {
            self.flags.push(flags);
            self.out.push_str("(?:");
        } else {
            if self.rest.starts_with(['*', '+', '?', '{']) {
                return None;
            }
            *self.flags.last_mut()? = flags;
        }
        Some(())
    }
}

/// The flags after those written in a group; nothing for one that is not known. `(?m)` is known
/// only where it changes nothing.
fn read_flags(written: &str, mut flags: Flags, has_lines: bool) -> Option<Flags> {
    let mut on = true;
    for flag in written.chars() {
        match flag {
            '-' if on => on = false,
            'i' => flags.folds = on,
            's' => flags.dot_is_all = on,
            'm' if on == has_lines => {}
            _ => return None,
        }
    }
    Some(flags)
}
