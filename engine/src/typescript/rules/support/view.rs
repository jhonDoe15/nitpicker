//! The file as the ESLint rules see it: a generic table of ESTree nodes (typescript-eslint shape) read from
//! oxc's own ESTree output. Parentheses are not nodes here, every node knows its parent, and fields are
//! reached by name, so a rule written against ESTree translates line by line.
use crate::typescript::strings::Halves;
use std::borrow::Cow;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    /// A string as written in the JSON, with a flag for escapes still to undo.
    Text(u32, u32, bool),
    Node(u32),
    List(u32, u32),
}

struct NodeData {
    kind: (u32, u32),
    start: u32,
    end: u32,
    parent: u32,
    fields: (u32, u32),
    /// One past the index of the last node inside this one: nodes are kept in the order they open.
    last: u32,
}

struct Field {
    key: (u32, u32),
    value: Value,
}

pub struct View {
    json: String,
    nodes: Vec<NodeData>,
    fields: Vec<Field>,
    items: Vec<Value>,
}

const NONE: u32 = u32::MAX;

struct Reader<'j> {
    bytes: &'j [u8],
    /// How lone surrogate halves are kept in the file's strings.
    halves: Halves,
    /// Strings written after the JSON, for the values typescript-estree computes differently from oxc.
    tail: Vec<u8>,
    at: usize,
    nodes: Vec<NodeData>,
    fields: Vec<Field>,
    items: Vec<Value>,
}

impl Reader<'_> {
    fn string(&mut self) -> (u32, u32, bool) {
        self.at += 1;
        let start = self.at;
        let mut escaped = false;
        while self.bytes[self.at] != b'"' {
            if self.bytes[self.at] == b'\\' {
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
        while self.at < self.bytes.len() && matches!(self.bytes[self.at], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
            self.at += 1;
        }
        std::str::from_utf8(&self.bytes[start..self.at]).ok().and_then(|text| text.parse().ok()).unwrap_or(f64::NAN)
    }

    fn value(&mut self) -> Value {
        match self.bytes[self.at] {
            b'{' => self.object(),
            b'[' => self.list(),
            b'"' => {
                let (start, end, escaped) = self.string();
                Value::Text(start, end, escaped)
            }
            b't' => { self.at += 4; Value::Bool(true) }
            b'f' => { self.at += 5; Value::Bool(false) }
            b'n' => { self.at += 4; Value::Null }
            _ => Value::Number(self.number()),
        }
    }

    fn list(&mut self) -> Value {
        self.at += 1;
        let mut found = Vec::new();
        while self.bytes[self.at] != b']' {
            found.push(self.value());
            if self.bytes[self.at] == b',' {
                self.at += 1;
            }
        }
        self.at += 1;
        let start = self.items.len() as u32;
        self.items.extend(found);
        Value::List(start, self.items.len() as u32)
    }

    fn object(&mut self) -> Value {
        self.at += 1;
        let index = self.nodes.len() as u32;
        self.nodes.push(NodeData { kind: (0, 0), start: 0, end: 0, parent: NONE, fields: (0, 0), last: 0 });
        let mut found = Vec::new();
        while self.bytes[self.at] != b'}' {
            let (key_start, key_end, _) = self.string();
            self.at += 1;
            let value = self.value();
            match (&self.bytes[key_start as usize..key_end as usize], value) {
                (b"type", Value::Text(start, end, _)) => self.nodes[index as usize].kind = (start, end),
                (b"start", Value::Number(offset)) => self.nodes[index as usize].start = offset as u32,
                (b"end", Value::Number(offset)) => self.nodes[index as usize].end = offset as u32,
                (b"range", _) => {}
                _ => found.push(Field { key: (key_start, key_end), value }),
            }
            if self.bytes[self.at] == b',' {
                self.at += 1;
            }
        }
        self.at += 1;
        self.nodes[index as usize].last = self.nodes.len() as u32;
        let (kind_start, kind_end) = self.nodes[index as usize].kind;
        if &self.bytes[kind_start as usize..kind_end as usize] == b"ParenthesizedExpression" {
            self.nodes[index as usize].kind = (0, 0);
            return found.into_iter().map(|field| field.value).find(|value| matches!(value, Value::Node(_))).unwrap_or(Value::Null);
        }
        for field in &found {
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
        self.fields.extend(found);
        self.nodes[index as usize].fields = (start, self.fields.len() as u32);
        match &self.bytes[kind_start as usize..kind_end as usize] {
            b"TaggedTemplateExpression" => self.tagged_template_texts(index),
            b"JSXAttribute" => self.attribute_text(index),
            _ => {}
        }
        Value::Node(index)
    }

    /// The slot of a field of a node, in `fields`.
    fn slot(&self, node: u32, key: &[u8]) -> Option<usize> {
        let (start, end) = self.nodes[node as usize].fields;
        (start as usize..end as usize).find(|at| {
            let (key_start, key_end) = self.fields[*at].key;
            &self.bytes[key_start as usize..key_end as usize] == key
        })
    }

    fn child(&self, node: u32, key: &[u8]) -> Option<u32> {
        match self.fields[self.slot(node, key)?].value {
            Value::Node(child) => Some(child),
            _ => None,
        }
    }

    fn read(&self, value: Value) -> Option<String> {
        match value {
            Value::Text(start, end, false) => Some(self.slice(start, end).to_string()),
            Value::Text(start, end, true) => {
                let raw = self.slice(start, end);
                serde_json::from_str(&format!("\"{raw}\"")).ok().or_else(|| lossy_unescape(raw))
            }
            _ => None,
        }
    }

    fn slice(&self, start: u32, end: u32) -> &str {
        let (start, end) = (start as usize, end as usize);
        if end <= self.bytes.len() {
            std::str::from_utf8(&self.bytes[start..end]).unwrap_or_default()
        } else {
            std::str::from_utf8(&self.tail[start - self.bytes.len()..end - self.bytes.len()]).unwrap_or_default()
        }
    }

    /// A string kept after the JSON, as a value.
    fn appended(&mut self, text: &str) -> Value {
        let quoted = serde_json::to_string(text).unwrap_or_default();
        let start = self.bytes.len() + self.tail.len() + 1;
        self.tail.extend(quoted.as_bytes());
        Value::Text(start as u32, (start + quoted.len() - 2) as u32, true)
    }

    /// typescript-estree gives the parts of a tagged template no cooked text when an `\x` or `\u` anywhere in the
    /// part is not followed by its digits, and the scanner's text otherwise: valid escapes read, the others as
    /// written. oxc gives none for any invalid escape, and a text for `\\x`.
    fn tagged_template_texts(&mut self, tag: u32) {
        let Some(literal) = self.child(tag, b"quasi") else { return };
        let Some(slot) = self.slot(literal, b"quasis") else { return };
        let Value::List(first, last) = self.fields[slot].value else { return };
        for item in first..last {
            let Value::Node(part) = self.items[item as usize] else { continue };
            let Some(value) = self.child(part, b"value") else { continue };
            let (Some(raw_slot), Some(cooked_slot)) = (self.slot(value, b"raw"), self.slot(value, b"cooked")) else { continue };
            let Some(raw) = self.read(self.fields[raw_slot].value) else { continue };
            let cooked = if !has_valid_escapes(&raw) {
                Value::Null
            } else if self.fields[cooked_slot].value == Value::Null {
                let scanned = self.halves.scanned(&raw);
                self.appended(&scanned)
            } else {
                continue;
            };
            self.fields[cooked_slot].value = cooked;
        }
    }

    /// typescript-estree decodes the character references of a JSX attribute string; oxc keeps them as written.
    fn attribute_text(&mut self, attribute: u32) {
        let Some(literal) = self.child(attribute, b"value") else { return };
        let Some(slot) = self.slot(literal, b"value") else { return };
        let Some(written) = self.read(self.fields[slot].value) else { return };
        let decoded = decode_references(&written, self.halves);
        if decoded != written {
            self.fields[slot].value = self.appended(&decoded);
        }
    }
}

/// typescript-estree's test of a tagged template part: `\u` must be followed by four hexadecimal digits or a brace,
/// `\x` by two hexadecimal digits, wherever they appear (also after a backslash that is itself escaped).
fn has_valid_escapes(raw: &str) -> bool {
    let units: Vec<char> = raw.chars().collect();
    let hex = |at: usize, count: usize| units.len() >= at + count && units[at..at + count].iter().all(char::is_ascii_hexdigit);
    !(0..units.len().saturating_sub(1)).any(|at| {
        units[at] == '\\' && (units[at + 1] == 'u' && !(hex(at + 2, 4) || units.get(at + 2) == Some(&'{')) || units[at + 1] == 'x' && !hex(at + 2, 2))
    })
}

/// `&name;`, `&#12;` and `&#xAB;` replaced by their characters, as typescript-estree does for JSX attribute strings;
/// a reference it does not know, or one beyond the last code point, stays as written.
fn decode_references(text: &str, halves: Halves) -> String {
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

impl View {
    /// `json` is compact ESTree JSON as oxc writes it: no white space between tokens.
    pub fn of(mut json: String, halves: Halves) -> View {
        let mut reader = Reader { bytes: json.as_bytes(), halves, tail: Vec::new(), at: 0, nodes: Vec::new(), fields: Vec::new(), items: Vec::new() };
        reader.value();
        let Reader { nodes, fields, items, tail, .. } = reader;
        json.push_str(std::str::from_utf8(&tail).unwrap_or_default());
        View { json, nodes, fields, items }
    }

    pub fn program(&self) -> Node<'_> {
        Node { view: self, index: 0 }
    }

    pub fn at(&self, index: u32) -> Node<'_> {
        Node { view: self, index }
    }

    /// Every node that has a type, in source order of their opening.
    pub fn nodes(&self) -> impl Iterator<Item = Node<'_>> {
        (0..self.nodes.len() as u32).map(|index| Node { view: self, index }).filter(|node| !node.kind().is_empty())
    }

    fn slice(&self, start: u32, end: u32) -> &str {
        &self.json[start as usize..end as usize]
    }

    pub fn text(&self, value: Value) -> Option<Cow<'_, str>> {
        match value {
            Value::Text(start, end, false) => Some(Cow::Borrowed(self.slice(start, end))),
            Value::Text(start, end, true) => {
                let raw = self.slice(start, end);
                serde_json::from_str::<String>(&self.json[start as usize - 1..end as usize + 1])
                    .ok()
                    .or_else(|| lossy_unescape(raw))
                    .map(Cow::Owned)
            }
            _ => None,
        }
    }

    /// A string as UTF-16 code units, which keeps the lone surrogates `text` can only hold lossily.
    pub fn utf16(&self, value: Value) -> Option<Vec<u16>> {
        let Value::Text(start, end, _) = value else { return None };
        unescape_utf16(self.slice(start, end))
    }

    pub fn items(&self, value: Value) -> &[Value] {
        match value {
            Value::List(start, end) => &self.items[start as usize..end as usize],
            _ => &[],
        }
    }
}

/// Decodes a JSON-escaped string body into UTF-16 units; unpaired surrogate escapes survive.
fn unescape_utf16(raw: &str) -> Option<Vec<u16>> {
    let mut units = Vec::with_capacity(raw.len());
    let mut characters = raw.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            let mut buffer = [0; 2];
            units.extend_from_slice(character.encode_utf16(&mut buffer));
            continue;
        }
        let unit = match characters.next()? {
            'n' => 0x0a,
            't' => 0x09,
            'r' => 0x0d,
            'b' => 0x08,
            'f' => 0x0c,
            'u' => u16::from_str_radix(&characters.by_ref().take(4).collect::<String>(), 16).ok()?,
            other => other as u16,
        };
        units.push(unit);
    }
    Some(units)
}

/// Fallback for strings serde rejects (a lone surrogate escape): each unpaired surrogate becomes U+FFFD.
fn lossy_unescape(raw: &str) -> Option<String> {
    unescape_utf16(raw).map(|units| String::from_utf16_lossy(&units))
}

#[derive(Clone, Copy)]
pub struct Node<'v> {
    pub view: &'v View,
    pub index: u32,
}

impl PartialEq for Node<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index
    }
}

impl<'v> Node<'v> {
    fn data(&self) -> &'v NodeData {
        &self.view.nodes[self.index as usize]
    }

    pub fn kind(&self) -> &'v str {
        let (start, end) = self.data().kind;
        self.view.slice(start, end)
    }

    pub fn is(&self, kind: &str) -> bool {
        self.kind() == kind
    }

    pub fn start(&self) -> u32 {
        self.data().start
    }

    pub fn end(&self) -> u32 {
        self.data().end
    }

    pub fn parent(&self) -> Option<Node<'v>> {
        let parent = self.data().parent;
        (parent != NONE).then(|| self.view.at(parent))
    }

    pub fn ancestors(&self) -> impl Iterator<Item = Node<'v>> {
        std::iter::successors(self.parent(), Node::parent)
    }

    pub fn get(&self, key: &str) -> Value {
        let (start, end) = self.data().fields;
        self.view.fields[start as usize..end as usize]
            .iter()
            .find(|field| self.view.slice(field.key.0, field.key.1) == key)
            .map_or(Value::Null, |field| field.value)
    }

    pub fn has(&self, key: &str) -> bool {
        let (start, end) = self.data().fields;
        self.view.fields[start as usize..end as usize].iter().any(|field| self.view.slice(field.key.0, field.key.1) == key)
    }

    /// The field when it is a node with a type.
    pub fn node(&self, key: &str) -> Option<Node<'v>> {
        match self.get(key) {
            Value::Node(index) => Some(self.view.at(index)).filter(|node| !node.kind().is_empty()),
            _ => None,
        }
    }

    /// The field as a list; holes and nulls are `None`.
    pub fn list(&self, key: &str) -> Vec<Option<Node<'v>>> {
        self.view.items(self.get(key)).iter().map(|item| match item {
            Value::Node(index) => Some(self.view.at(*index)),
            _ => None,
        }).collect()
    }

    pub fn nodes(&self, key: &str) -> Vec<Node<'v>> {
        self.list(key).into_iter().flatten().collect()
    }

    pub fn text(&self, key: &str) -> Option<Cow<'v, str>> {
        self.view.text(self.get(key))
    }

    pub fn flag(&self, key: &str) -> bool {
        self.get(key) == Value::Bool(true)
    }

    /// `nodeChildren` of the ESLint helpers: every field that is a node, and the nodes of every list field, in the key
    /// order of typescript-estree's nodes (fields sorted by name, lists in order). oxc emits fields in its own order,
    /// so a rule that reports the first node found must walk this order to pick the node its JS original picks.
    pub fn children(&self) -> Vec<Node<'v>> {
        let (start, end) = self.data().fields;
        let mut fields: Vec<&Field> = self.view.fields[start as usize..end as usize].iter().collect();
        fields.sort_by_key(|field| self.view.slice(field.key.0, field.key.1));
        let mut found = Vec::new();
        for field in fields {
            match field.value {
                Value::Node(index) => found.push(self.view.at(index)),
                Value::List(..) => found.extend(self.view.items(field.value).iter().filter_map(|item| match item {
                    Value::Node(index) => Some(self.view.at(*index)),
                    _ => None,
                })),
                _ => {}
            }
        }
        found.retain(|node| !node.kind().is_empty());
        found
    }

    /// The node and everything under it, parents before children, in `children` order.
    pub fn descendants(&self) -> Vec<Node<'v>> {
        let mut found = vec![*self];
        let mut index = 0;
        while index < found.len() {
            let children = found[index].children();
            found.splice(index + 1..index + 1, children);
            index += 1;
        }
        found
    }

    /// The fields of the node as written, by name.
    pub fn fields(&self) -> impl Iterator<Item = (&'v str, Value)> + use<'v> {
        let (start, end) = self.data().fields;
        let view = self.view;
        view.fields[start as usize..end as usize].iter().map(move |field| (view.slice(field.key.0, field.key.1), field.value))
    }

    /// Every typed node under this one, parents before children: a node's descendants are the nodes that opened
    /// after it and before it closed.
    pub fn subtree(&self) -> impl Iterator<Item = Node<'v>> + use<'v> {
        let view = self.view;
        (self.index + 1..self.data().last).map(move |index| view.at(index)).filter(|node| !node.kind().is_empty())
    }

    /// `nameOf` of the ESLint helpers: the `name` of any node that has one as a string.
    pub fn name(&self) -> Option<Cow<'v, str>> {
        self.text("name")
    }

    /// `contains` of the ESLint helpers: by range.
    pub fn contains(&self, other: Node) -> bool {
        self.start() <= other.start() && other.end() <= self.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_escapes_typescript_estree_calls_invalid() {
        assert!(has_valid_escapes(r"C:\dir \u{zz} \u0041 \x41 \n"));
        assert!(!has_valid_escapes(r"\u00"));
        assert!(!has_valid_escapes(r"\xZ"));
        assert!(!has_valid_escapes(r"\\x"));
        assert!(!has_valid_escapes(r"a\u"));
    }

    #[test]
    fn children_follow_typescript_estree_key_order() {
        // Keys are written in oxc's order (block, handler, finalizer); typescript-estree sorts them.
        let json = r#"{"type":"Program","start":0,"end":9,"body":[{"type":"TryStatement","start":0,"end":9,"block":{"type":"BlockStatement","start":0,"end":1,"body":[]},"handler":{"type":"CatchClause","start":2,"end":3,"param":null,"body":{"type":"BlockStatement","start":2,"end":3,"body":[]}},"finalizer":{"type":"BlockStatement","start":4,"end":5,"body":[]}}]}"#;
        let view = View::of(json.to_string(), Halves::of("x"));
        let statement = view.program().nodes("body")[0];
        let kinds = |nodes: Vec<Node>| nodes.iter().map(|node| (node.kind().to_string(), node.start())).collect::<Vec<_>>();
        let expected = vec![("BlockStatement".to_string(), 0), ("BlockStatement".to_string(), 4), ("CatchClause".to_string(), 2)];
        assert_eq!(kinds(statement.children()), expected);
        let walked = kinds(statement.descendants());
        assert_eq!(walked[0], ("TryStatement".to_string(), 0));
        assert_eq!(walked[1..4], expected[..]);
    }

    #[test]
    fn text_keeps_strings_with_a_lone_surrogate() {
        let json = r#"{"type":"Program","start":0,"end":9,"body":[{"type":"ExpressionStatement","start":0,"end":9,"expression":{"type":"Literal","start":0,"end":8,"value":"a\ud800b\ud83d\ude00\n","raw":"x"}}]}"#;
        let view = View::of(json.to_string(), Halves::of("x"));
        let literal = view.program().nodes("body")[0].node("expression").unwrap();
        assert_eq!(literal.text("value").as_deref(), Some("a\u{fffd}b\u{1f600}\n"));
    }

    #[test]
    fn decodes_the_references_typescript_estree_knows() {
        let halves = Halves::of("x");
        assert_eq!(decode_references("&#x41;&#66;&quot;&nbsp;|", halves), "AB\"\u{a0}|");
        assert_eq!(decode_references("&nosuch; &#1114112; &amp &;", halves), "&nosuch; &#1114112; &amp &;");
    }
}
