//! The node table both readers of the tree fill, and the values typescript-estree computes differently from oxc.
use super::Value;
use super::text::{has_valid_escapes, kept_unescape};
use crate::typescript::strings::Halves;
use rustc_hash::FxHashSet;
use std::cell::RefCell;

pub(super) const NONE: u32 = u32::MAX;

pub(super) struct NodeData {
    /// The `type`; empty for an object that is not a node.
    pub kind: &'static str,
    pub start: u32,
    pub end: u32,
    pub parent: u32,
    pub fields: (u32, u32),
    /// The range of `children` that holds the nodes right under this one.
    pub children: (u32, u32),
    /// One past the index of the last node inside this one: nodes are kept in the order they open.
    pub last: u32,
    /// The marks of the names of the first fields, a byte each, zero where there is no field.
    pub marks: u128,
}

impl NodeData {
    pub fn open() -> NodeData {
        NodeData {
            kind: "",
            start: 0,
            end: 0,
            parent: NONE,
            fields: (0, 0),
            children: (0, 0),
            last: 0,
            marks: 0,
        }
    }
}

/// The types and keys of ESTree nodes are a small fixed set; each distinct one is kept once per thread for the life
/// of the process.
pub(super) fn interned(name: &str) -> &'static str {
    thread_local! {
        static NAMES: RefCell<FxHashSet<&'static str>> = RefCell::default();
    }
    NAMES.with_borrow_mut(|names| {
        if let Some(found) = names.get(name) {
            return *found;
        }
        let kept: &'static str = Box::leak(name.to_string().into_boxed_str());
        names.insert(kept);
        kept
    })
}

/// How many fields of a node have a mark. Few nodes have more, and those are looked through one by one.
const MARKED: usize = 16;
const EACH_BYTE: u128 = u128::from_le_bytes([1; MARKED]);

/// A byte that tells most field names apart, never zero. The compiler works it out for a name written in the code.
#[inline(always)]
pub(super) const fn mark(name: &str) -> u8 {
    let bytes = name.as_bytes();
    let length = bytes.len();
    if length == 0 {
        return 0x80;
    }
    let ends = bytes[0].wrapping_mul(7) ^ bytes[length - 1].wrapping_mul(3).wrapping_add(length as u8);
    (ends ^ bytes[length / 2].wrapping_mul(29)) | 0x80
}

fn marks(fields: &[Field]) -> u128 {
    let mut found = [0; MARKED];
    for (kept, field) in found.iter_mut().zip(fields) {
        *kept = mark(field.key);
    }
    u128::from_le_bytes(found)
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
    /// The typed nodes right under each node, one node after the other: its fields sorted by name, lists in order.
    pub children: Vec<u32>,
    /// The fields of the node being closed that hold nodes, kept for its room.
    pub held: Vec<Field>,
}

impl Table {
    /// Keeps the fields of a node that has closed and makes it the parent of the nodes they hold. A parenthesized
    /// expression is no node in typescript-estree: it stays a node without a type, and its expression stands in for it.
    pub fn close(&mut self, index: u32, found: &[Field], parenthesized: bool) -> Value {
        let node = &mut self.nodes[index as usize];
        if parenthesized {
            node.kind = "";
            return found
                .iter()
                .map(|field| field.value)
                .find(|value| matches!(value, Value::Node(_)))
                .unwrap_or(Value::Null);
        }
        self.nodes[index as usize].children = self.adopt_all(index, found);
        let start = self.fields.len() as u32;
        self.fields.extend_from_slice(found);
        self.nodes[index as usize].fields = (start, self.fields.len() as u32);
        self.nodes[index as usize].marks = marks(found);
        Value::Node(index)
    }

    fn children_end(&self) -> u32 {
        u32::try_from(self.children.len()).unwrap_or(NONE)
    }

    /// Makes the node the parent of the nodes the fields hold, and gives the range of `children` that lists them.
    fn adopt_all(&mut self, index: u32, found: &[Field]) -> (u32, u32) {
        let nodes_or_lists = |field: &&Field| matches!(field.value, Value::Node(_) | Value::List(..));
        self.held.clear();
        self.held.extend(found.iter().filter(nodes_or_lists));
        self.held.sort_by_key(|field| field.key);
        let first = self.children_end();
        for at in 0..self.held.len() {
            match self.held[at].value {
                Value::Node(child) => self.adopt(index, child),
                Value::List(start, end) => self.adopt_items(index, start, end),
                _ => {}
            }
        }
        (first, self.children_end())
    }

    fn adopt_items(&mut self, parent: u32, start: u32, end: u32) {
        for item in start..end {
            if let Value::Node(child) = self.items[item as usize] {
                self.adopt(parent, child);
            }
        }
    }

    fn adopt(&mut self, parent: u32, child: u32) {
        let node = &mut self.nodes[child as usize];
        node.parent = parent;
        if !node.kind.is_empty() {
            self.children.push(child);
        }
    }

    /// The values typescript-estree computes differently from oxc, once every node is in.
    pub fn finish(&mut self, halves: Halves) {
        for index in 0..self.nodes.len() as u32 {
            match self.nodes[index as usize].kind {
                "TaggedTemplateExpression" => self.tagged_template_texts(index, halves),
                "TSLiteralType" => self.type_template_texts(index, halves),
                "JSXAttribute" => self.attribute_text(index, halves),
                _ => {}
            }
        }
    }

    /// The slot of a field of a node, in `fields`.
    #[inline(always)]
    pub fn slot(&self, node: u32, key: &str) -> Option<usize> {
        self.marked_slot(node, mark(key), key)
    }

    /// Rules look for fields more than they do anything else, mostly for one the node does not have. The marks of the
    /// node are compared all at once, and only a field with the same mark by its name.
    fn marked_slot(&self, node: u32, mark: u8, key: &str) -> Option<usize> {
        let node = &self.nodes[node as usize];
        let (start, end) = (node.fields.0 as usize, node.fields.1 as usize);
        let differing = node.marks ^ (EACH_BYTE * u128::from(mark));
        // The lowest bit set is at a byte that is zero; those above it may be at others too.
        let mut equal = differing.wrapping_sub(EACH_BYTE) & !differing & (EACH_BYTE << 7);
        while equal != 0 {
            let at = start + (equal.trailing_zeros() / 8) as usize;
            if at < end && self.fields[at].key == key {
                return Some(at);
            }
            equal &= equal - 1;
        }
        (start + MARKED..end).find(|at| self.fields[*at].key == key)
    }

    fn child(&self, node: u32, key: &str) -> Option<u32> {
        match self.fields[self.slot(node, key)?].value {
            Value::Node(child) => Some(child),
            _ => None,
        }
    }

    fn read(&self, value: Value, halves: Halves) -> Option<String> {
        let Value::Text(start, end, escaped) = value else {
            return None;
        };
        if !escaped {
            return Some(self.text[start as usize..end as usize].to_string());
        }
        serde_json::from_str(&self.text[(start as usize - 1)..=(end as usize)])
            .ok()
            .or_else(|| kept_unescape(&self.text[start as usize..end as usize], halves))
    }

    /// A string kept after the others, as a value; a lone half is written as the `\uXXXX` escape oxc writes.
    fn appended(&mut self, text: &str, halves: Halves) -> Value {
        let quoted = halves.quoted(text);
        let start = self.text.len();
        self.text.push_str(&quoted);
        Value::Text(start as u32 + 1, self.text.len() as u32 - 1, true)
    }

    /// typescript-estree gives the parts of a tagged template no cooked text when an `\x` or `\u` anywhere in the
    /// part is not followed by its digits, and the scanner's text otherwise: valid escapes read, the others as
    /// written. oxc gives none for any invalid escape, and a text for `\\x`.
    fn tagged_template_texts(&mut self, tag: u32, halves: Halves) {
        let Some(literal) = self.child(tag, "quasi") else {
            return;
        };
        self.cook_parts(literal, halves, true);
    }

    /// A template literal type without placeholders keeps the scanner's text of its odd escapes, where oxc keeps none.
    fn type_template_texts(&mut self, literal_type: u32, halves: Halves) {
        let Some(literal) = self
            .child(literal_type, "literal")
            .filter(|literal| self.nodes[*literal as usize].kind == "TemplateLiteral")
        else {
            return;
        };
        self.cook_parts(literal, halves, false);
    }

    /// Gives each part of the template the scanner's cooked text where oxc gives none; with `tagged`, no cooked text
    /// where typescript-estree's test of a tagged template finds an escape it calls invalid.
    fn cook_parts(&mut self, literal: u32, halves: Halves, tagged: bool) {
        let Some(slot) = self.slot(literal, "quasis") else {
            return;
        };
        let Value::List(first, last) = self.fields[slot].value else {
            return;
        };
        for item in first..last {
            let Value::Node(part) = self.items[item as usize] else {
                continue;
            };
            let Some(value) = self.child(part, "value") else {
                continue;
            };
            let (Some(raw_slot), Some(cooked_slot)) = (self.slot(value, "raw"), self.slot(value, "cooked")) else {
                continue;
            };
            let Some(raw) = self.read(self.fields[raw_slot].value, halves) else {
                continue;
            };
            let cooked = if tagged && !has_valid_escapes(&raw) {
                Value::Null
            } else if self.fields[cooked_slot].value == Value::Null {
                let scanned = halves.scanned(&raw);
                self.appended(&scanned, halves)
            } else {
                continue;
            };
            self.fields[cooked_slot].value = cooked;
        }
    }

    /// typescript-estree decodes the character references of a JSX attribute string; oxc keeps them as written.
    fn attribute_text(&mut self, attribute: u32, halves: Halves) {
        let Some(literal) = self.child(attribute, "value") else {
            return;
        };
        let Some(slot) = self.slot(literal, "value") else {
            return;
        };
        let Some(written) = self.read(self.fields[slot].value, halves) else {
            return;
        };
        let decoded = decode_references(&written, halves);
        if decoded != written {
            self.fields[slot].value = self.appended(&decoded, halves);
        }
    }
}

/// `&name;`, `&#12;` and `&#xAB;` replaced by their characters, as typescript-estree does for JSX attribute strings;
/// a reference it does not know, or one beyond the last code point, stays as written. A numeric reference to a
/// surrogate half is that half alone, and two that make a pair read as the one character, as in a JavaScript string.
pub(super) fn decode_references(text: &str, halves: Halves) -> String {
    let mut units: Vec<u16> = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        units.extend(rest[..at].encode_utf16());
        rest = &rest[at..];
        let Some(end) = rest.find(';') else { break };
        let body = &rest[1..end];
        let decoded = if let Some(digits) = body.strip_prefix("#x") {
            code_point(digits, 16)
        } else if let Some(digits) = body.strip_prefix('#') {
            code_point(digits, 10)
        } else if !body.is_empty() && body.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
            oxc_syntax::xml_entities::XML_ENTITIES
                .get(body)
                .map(|character| u32::from(*character))
        } else {
            None
        };
        if let Some(code) = decoded {
            push_code(&mut units, code);
            rest = &rest[end + 1..];
        } else {
            units.push(u16::from(b'&'));
            rest = &rest[1..];
        }
    }
    units.extend(rest.encode_utf16());
    halves.from_units(units.into_iter())
}

/// `String.fromCodePoint` of the digits, for a code point up to the last one.
fn code_point(digits: &str, radix: u32) -> Option<u32> {
    if digits.is_empty() || !digits.chars().all(|digit| digit.is_digit(radix)) {
        return None;
    }
    u32::from_str_radix(digits, radix)
        .ok()
        .filter(|value| *value <= 0x10_ffff)
}

fn push_code(units: &mut Vec<u16>, code: u32) {
    match char::from_u32(code) {
        Some(character) => units.extend_from_slice(character.encode_utf16(&mut [0; 2])),
        None => units.push(code as u16),
    }
}
