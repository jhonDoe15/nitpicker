use crate::rust::rules::support::{View, arguments, callee, receiver};

const OPENS: &[&str] = &["unwrap", "expect", "unwrap_or_else"];

const KEEPS: &[&str] = &["map_err", "ok", "context", "with_context"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Library {
    Std,
    ParkingLot,
    Tokio,
}

impl Library {
    pub fn of(path: &str) -> Option<(Library, bool)> {
        let name = path.rsplit("::").next().unwrap_or_default();
        if !matches!(name, "Mutex" | "RwLock") {
            return None;
        }
        let library = match path.split("::").next().unwrap_or_default() {
            "std" => Library::Std,
            "parking_lot" => Library::ParkingLot,
            "tokio" => Library::Tokio,
            _ => return None,
        };
        Some((library, name == "RwLock"))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum How {
    Lock,
    Read,
    Write,
}

#[derive(Clone, Debug)]
pub struct Take {
    pub path: Vec<String>,
    pub how: How,
    pub awaited: bool,
    pub unwrapped: bool,
    pub at: usize,
    pub line: usize,
    pub column: usize,
}

impl Take {
    pub fn of(view: &View, call: u32) -> Option<Take> {
        if view.kind(call) != "call_expression" || !arguments(view, call).is_empty() {
            return None;
        }
        let how = match callee(view, call)? {
            "lock" => How::Lock,
            "read" => How::Read,
            "write" => How::Write,
            _ => return None,
        };
        let path = path_from_self(view, receiver(view, call)?)?;
        let at = view.nodes[call as usize].start;
        let (line, column) = view.place(&view.file.text, at);
        Some(Take {
            path,
            how,
            awaited: awaited(view, call),
            unwrapped: false,
            at,
            line,
            column,
        })
    }

    pub fn named(view: &View, value: u32) -> Option<Take> {
        let text: String = view.text(value).split_whitespace().collect();
        let at = view.nodes[value as usize].start;
        let (line, column) = view.place(&view.file.text, at);
        let path = vec![text];
        let of_self = path[0].contains("self.");
        of_self.then_some(Take {
            path,
            how: How::Lock,
            awaited: false,
            unwrapped: false,
            at,
            line,
            column,
        })
    }

    pub fn fits(&self, shared: bool) -> bool {
        shared == (self.how != How::Lock)
    }

    pub fn waits(&self, library: Library) -> bool {
        self.awaited == (library == Library::Tokio)
    }

    pub fn holds(&self, library: Library) -> bool {
        self.waits(library) && self.unwrapped == (library == Library::Std)
    }

    pub fn clashes(&self, held: &Take, library: Library) -> bool {
        let both_read = self.how == How::Read && held.how == How::Read;
        let same_kind = (self.how == How::Lock) == (held.how == How::Lock);
        self.waits(library) && self.path == held.path && same_kind && !both_read
    }
}

pub fn awaited(view: &View, call: u32) -> bool {
    view.parent(call)
        .is_some_and(|outer| view.kind(outer) == "await_expression")
}

fn path_from_self(view: &View, node: u32) -> Option<Vec<String>> {
    let mut path = Vec::new();
    let mut at = node;
    while view.kind(at) == "field_expression" {
        path.push(view.text(view.field(at, "field")?).to_string());
        at = view.field(at, "value")?;
    }
    path.reverse();
    (view.kind(at) == "self" && !path.is_empty()).then_some(path)
}

pub fn taken_by(view: &View, value: u32, opened_by_pattern: bool) -> Option<Take> {
    let mut at = value;
    let mut opened = opened_by_pattern;
    let mut kept = false;
    loop {
        let method = callee(view, at).filter(|_| view.kind(at) == "call_expression");
        let opens = view.kind(at) == "try_expression" || method.is_some_and(|name| OPENS.contains(&name));
        let keeps = method.is_some_and(|name| KEEPS.contains(&name));
        if opens && (opened || kept) {
            return None;
        }
        opened |= opens;
        kept |= keeps && !opened;
        at = match view.kind(at) {
            "try_expression" | "await_expression" | "parenthesized_expression" => view.children(at).first().copied()?,
            _ if opens || keeps => receiver(view, at)?,
            _ => break,
        };
    }
    let take = Take::of(view, at).filter(|_| !kept)?;
    Some(Take {
        unwrapped: opened,
        ..take
    })
}
