//! The table read back from oxc's ESTree JSON text: the way the view was built before `build`, kept for one release
//! behind `--debug estree-view=json`, and `--debug estree-view=compare`, which names where the two differ.
use super::Value;
use super::table::{Field, NodeData, Table};
use std::cell::RefCell;
use std::collections::HashSet;

struct Reader {
    table: Table,
    at: usize,
}

/// The keys of ESTree nodes are a small fixed set; each distinct one is kept once per thread for the life of the
/// process.
fn interned(key: &str) -> &'static str {
    thread_local! {
        static KEYS: RefCell<HashSet<&'static str>> = RefCell::default();
    }
    KEYS.with_borrow_mut(|keys| {
        if let Some(found) = keys.get(key) {
            return *found;
        }
        let kept: &'static str = Box::leak(key.to_string().into_boxed_str());
        keys.insert(kept);
        kept
    })
}

impl Reader {
    fn byte(&self) -> u8 {
        self.table.text.as_bytes()[self.at]
    }

    fn string(&mut self) -> (u32, u32, bool) {
        self.at += 1;
        let start = self.at;
        let mut escaped = false;
        while self.byte() != b'"' {
            if self.byte() == b'\\' {
                escaped = true;
                self.at += 1;
            }
            self.at += 1;
        }
        self.at += 1;
        (start as u32, (self.at - 1) as u32, escaped)
    }

    fn number(&mut self) -> f64 {
        let start = self.at;
        let bytes = self.table.text.as_bytes();
        while self.at < bytes.len() && matches!(bytes[self.at], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
            self.at += 1;
        }
        self.table.text[start..self.at].parse().unwrap_or(f64::NAN)
    }

    fn value(&mut self) -> Value {
        match self.byte() {
            b'{' => self.object(),
            b'[' => self.list(),
            b'"' => {
                let (start, end, escaped) = self.string();
                Value::Text(start, end, escaped)
            }
            b't' => {
                self.at += 4;
                Value::Bool(true)
            }
            b'f' => {
                self.at += 5;
                Value::Bool(false)
            }
            b'n' => {
                self.at += 4;
                Value::Null
            }
            _ => Value::Number(self.number()),
        }
    }

    fn list(&mut self) -> Value {
        self.at += 1;
        let mut found = Vec::new();
        while self.byte() != b']' {
            found.push(self.value());
            if self.byte() == b',' {
                self.at += 1;
            }
        }
        self.at += 1;
        let start = self.table.items.len() as u32;
        self.table.items.extend(found);
        Value::List(start, self.table.items.len() as u32)
    }

    fn object(&mut self) -> Value {
        self.at += 1;
        let index = self.table.nodes.len() as u32;
        self.table.nodes.push(NodeData::open());
        let mut found = Vec::new();
        while self.byte() != b'}' {
            let (key_start, key_end, _) = self.string();
            self.at += 1;
            let value = self.value();
            let node = &mut self.table.nodes[index as usize];
            match (&self.table.text[key_start as usize..key_end as usize], value) {
                ("type", Value::Text(start, end, _)) => node.kind = (start, end),
                ("start", Value::Number(offset)) => node.start = offset as u32,
                ("end", Value::Number(offset)) => node.end = offset as u32,
                ("range", _) => {}
                (key, _) => found.push(Field {
                    key: interned(key),
                    value,
                }),
            }
            if self.byte() == b',' {
                self.at += 1;
            }
        }
        self.at += 1;
        self.table.nodes[index as usize].last = self.table.nodes.len() as u32;
        let (kind_start, kind_end) = self.table.nodes[index as usize].kind;
        let parenthesized = &self.table.text[kind_start as usize..kind_end as usize] == "ParenthesizedExpression";
        self.table.close(index, &found, parenthesized)
    }
}

/// `json` is compact ESTree JSON as oxc writes it: no white space between tokens.
pub(super) fn read(json: String) -> Table {
    let mut reader = Reader {
        table: Table {
            text: json,
            ..Table::default()
        },
        at: 0,
    };
    reader.value();
    reader.table
}

/// The first difference between two tables, as a line for a person.
pub(super) fn difference(built: &Table, read: &Table) -> Option<String> {
    if built.nodes.len() != read.nodes.len() {
        return Some(format!("{} nodes built, {} read", built.nodes.len(), read.nodes.len()));
    }
    for (index, (one, other)) in built.nodes.iter().zip(&read.nodes).enumerate() {
        let kind = text(built, one.kind);
        let place = format!("node {index} ({kind} at {})", one.start);
        if kind != text(read, other.kind)
            || (one.start, one.end, one.parent, one.last) != (other.start, other.end, other.parent, other.last)
        {
            return Some(format!("{place}: type, range, parent or extent differ"));
        }
        let fields = |table: &Table, (start, end): (u32, u32)| table.fields[start as usize..end as usize].to_vec();
        let (mine, theirs) = (fields(built, one.fields), fields(read, other.fields));
        if mine.len() != theirs.len() {
            return Some(format!("{place}: {} fields built, {} read", mine.len(), theirs.len()));
        }
        for (field, expected) in mine.iter().zip(&theirs) {
            if field.key != expected.key || !same(built, field.value, read, expected.value) {
                return Some(format!("{place}: field {} differs from {}", field.key, expected.key));
            }
        }
    }
    None
}

fn text(table: &Table, (start, end): (u32, u32)) -> &str {
    &table.text[start as usize..end as usize]
}

fn same(built: &Table, one: Value, read: &Table, other: Value) -> bool {
    match (one, other) {
        (Value::Text(start, end, escaped), Value::Text(other_start, other_end, other_escaped)) => {
            escaped == other_escaped && text(built, (start, end)) == text(read, (other_start, other_end))
        }
        (Value::Number(number), Value::Number(other_number)) => number.to_bits() == other_number.to_bits(),
        (Value::List(start, end), Value::List(other_start, other_end)) => {
            end - start == other_end - other_start
                && (0..end - start).all(|at| {
                    same(
                        built,
                        built.items[(start + at) as usize],
                        read,
                        read.items[(other_start + at) as usize],
                    )
                })
        }
        _ => one == other,
    }
}

/// Names the difference on stderr with the start of the file, to find the file by.
pub(super) fn report(built: &Table, read: &Table, source: &str) {
    if let Some(found) = difference(built, read) {
        let opening: String = source.chars().take(80).collect::<String>().replace('\n', " ");
        eprintln!(
            "nitpicker-engine: estree-view: the built view differs from the JSON one: {found}; file starts {opening:?}"
        );
    }
}
