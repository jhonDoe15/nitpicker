//! The node table both readers of the tree fill, and the values typescript-estree computes differently from oxc.
use super::Value;
use super::text::lossy_unescape;
use crate::typescript::strings::Halves;

pub(super) const NONE: u32 = u32::MAX;

pub(super) struct NodeData {
    /// The `type`, as a range of `text`; empty for an object that is not a node.
    pub kind: (u32, u32),
    pub start: u32,
    pub end: u32,
    pub parent: u32,
    pub fields: (u32, u32),
    /// One past the index of the last node inside this one: nodes are kept in the order they open.
    pub last: u32,
}

impl NodeData {
    pub fn open() -> NodeData {
        NodeData { kind: (0, 0), start: 0, end: 0, parent: NONE, fields: (0, 0), last: 0 }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Field {
    pub key: &'static str,
    pub value: Value,
}

/// Strings are kept JSON-escaped in `text`: a `Value::Text` is the range inside the quotes.
#[derive(Default)]
pub(super) struct Table {
    pub text: String,
    pub nodes: Vec<NodeData>,
    pub fields: Vec<Field>,
    pub items: Vec<Value>,
}

impl Table {
    /// Keeps the fields of a node that has closed and makes it the parent of the nodes they hold. A parenthesized
    /// expression is no node in typescript-estree: it stays a node without a type, and its expression stands in for it.
    pub fn close(&mut self, index: u32, found: &[Field], parenthesized: bool) -> Value {
        let node = &mut self.nodes[index as usize];
        if parenthesized {
            node.kind = (0, 0);
            return found.iter().map(|field| field.value).find(|value| matches!(value, Value::Node(_))).unwrap_or(Value::Null);
        }
        for field in found {
            match field.value {
                Value::Node(child) => self.nodes[child as usize].parent = index,
                Value::List(start, end) => {
                    for item in start..end {
                        if let Value::Node(child) = self.items[item as usize] {
                            self.nodes[child as usize].parent = index;
                        }
                    }
                }
                _ => {}
            }
        }
        let start = self.fields.len() as u32;
        self.fields.extend_from_slice(found);
        self.nodes[index as usize].fields = (start, self.fields.len() as u32);
        Value::Node(index)
    }

    /// The values typescript-estree computes differently from oxc, once every node is in.
    pub fn finish(&mut self, halves: Halves) {
        for index in 0..self.nodes.len() as u32 {
            match self.kind(index) {
                "TaggedTemplateExpression" => self.tagged_template_texts(index, halves),
                "JSXAttribute" => self.attribute_text(index, halves),
                _ => {}
            }
        }
    }

    fn kind(&self, index: u32) -> &str {
        let (start, end) = self.nodes[index as usize].kind;
        &self.text[start as usize..end as usize]
    }

    /// The slot of a field of a node, in `fields`.
    fn slot(&self, node: u32, key: &str) -> Option<usize> {
        let (start, end) = self.nodes[node as usize].fields;
        (start as usize..end as usize).find(|at| self.fields[*at].key == key)
    }

    fn child(&self, node: u32, key: &str) -> Option<u32> {
        match self.fields[self.slot(node, key)?].value {
            Value::Node(child) => Some(child),
            _ => None,
        }
    }

    fn read(&self, value: Value) -> Option<String> {
        let Value::Text(start, end, escaped) = value else { return None };
        if !escaped {
            return Some(self.text[start as usize..end as usize].to_string());
        }
        serde_json::from_str(&self.text[start as usize - 1..end as usize + 1]).ok().or_else(|| lossy_unescape(&self.text[start as usize..end as usize]))
    }

    /// A string kept after the others, as a value.
    fn appended(&mut self, text: &str) -> Value {
        let quoted = serde_json::to_string(text).unwrap_or_default();
        let start = self.text.len();
        self.text.push_str(&quoted);
        Value::Text(start as u32 + 1, self.text.len() as u32 - 1, true)
    }

    /// typescript-estree gives the parts of a tagged template no cooked text when an `\x` or `\u` anywhere in the
    /// part is not followed by its digits, and the scanner's text otherwise: valid escapes read, the others as
    /// written. oxc gives none for any invalid escape, and a text for `\\x`.
    fn tagged_template_texts(&mut self, tag: u32, halves: Halves) {
        let Some(literal) = self.child(tag, "quasi") else { return };
        let Some(slot) = self.slot(literal, "quasis") else { return };
        let Value::List(first, last) = self.fields[slot].value else { return };
        for item in first..last {
            let Value::Node(part) = self.items[item as usize] else { continue };
            let Some(value) = self.child(part, "value") else { continue };
            let (Some(raw_slot), Some(cooked_slot)) = (self.slot(value, "raw"), self.slot(value, "cooked")) else { continue };
            let Some(raw) = self.read(self.fields[raw_slot].value) else { continue };
            let cooked = if !has_valid_escapes(&raw) {
                Value::Null
            } else if self.fields[cooked_slot].value == Value::Null {
                let scanned = halves.scanned(&raw);
                self.appended(&scanned)
            } else {
                continue;
            };
            self.fields[cooked_slot].value = cooked;
        }
    }

    /// typescript-estree decodes the character references of a JSX attribute string; oxc keeps them as written.
    fn attribute_text(&mut self, attribute: u32, halves: Halves) {
        let Some(literal) = self.child(attribute, "value") else { return };
        let Some(slot) = self.slot(literal, "value") else { return };
        let Some(written) = self.read(self.fields[slot].value) else { return };
        let decoded = decode_references(&written, halves);
        if decoded != written {
            self.fields[slot].value = self.appended(&decoded);
        }
    }
}

/// typescript-estree's test of a tagged template part: `\u` must be followed by four hexadecimal digits or a brace,
/// `\x` by two hexadecimal digits, wherever they appear (also after a backslash that is itself escaped).
pub(super) fn has_valid_escapes(raw: &str) -> bool {
    let units: Vec<char> = raw.chars().collect();
    let hex = |at: usize, count: usize| units.len() >= at + count && units[at..at + count].iter().all(char::is_ascii_hexdigit);
    !(0..units.len().saturating_sub(1)).any(|at| {
        units[at] == '\\' && (units[at + 1] == 'u' && !(hex(at + 2, 4) || units.get(at + 2) == Some(&'{')) || units[at + 1] == 'x' && !hex(at + 2, 2))
    })
}

/// `&name;`, `&#12;` and `&#xAB;` replaced by their characters, as typescript-estree does for JSX attribute strings;
/// a reference it does not know, or one beyond the last code point, stays as written.
pub(super) fn decode_references(text: &str, halves: Halves) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest.find(';') else { break };
        let body = &rest[1..end];
        let decoded = if let Some(digits) = body.strip_prefix("#x") {
            code_point(digits, 16, halves)
        } else if let Some(digits) = body.strip_prefix('#') {
            code_point(digits, 10, halves)
        } else if !body.is_empty() && body.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
            oxc_syntax::xml_entities::XML_ENTITIES.get(body).map(char::to_string)
        } else {
            None
        };
        match decoded {
            Some(character) => {
                out.push_str(&character);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn code_point(digits: &str, radix: u32, halves: Halves) -> Option<String> {
    if digits.is_empty() || !digits.chars().all(|digit| digit.is_digit(radix)) {
        return None;
    }
    let value = u64::from_str_radix(digits, radix).unwrap_or(u64::MAX);
    match char::from_u32(u32::try_from(value).ok()?) {
        Some(character) => Some(character.to_string()),
        None if value <= 0x10_ffff => Some(halves.from_units([value as u16].into_iter())),
        None => None,
    }
}
