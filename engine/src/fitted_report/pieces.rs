//! `compactJsonLines`: compact JSON, except that a value holding a list of 256 or more items is written with one
//! member or item per line.
use std::io::{self, Write};

use serde::Deserialize;
use serde::de::{Deserializer, MapAccess, Visitor};
use serde_json::value::RawValue;

const SPLIT_ITEMS: usize = 256;
const MAX_SPLIT_DEPTH: usize = 8;

/// The members of an object in the order they are written.
pub(super) struct Members<'a>(Vec<(String, &'a RawValue)>);

impl<'de: 'a, 'a> Deserialize<'de> for Members<'a> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Ordered<'a>(std::marker::PhantomData<&'a ()>);
        impl<'de: 'a, 'a> Visitor<'de> for Ordered<'a> {
            type Value = Members<'a>;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("an object")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut members = Vec::new();
                while let Some(member) = map.next_entry::<String, &'de RawValue>()? {
                    members.push(member);
                }
                Ok(Members(members))
            }
        }
        deserializer.deserialize_map(Ordered(std::marker::PhantomData))
    }
}

impl Members<'_> {
    pub(super) fn has(&self, name: &str) -> bool {
        self.0.iter().any(|(key, _)| key == name)
    }

    /// The bytes of the report without a finding, as `JSON.stringify` writes it.
    pub(super) fn empty_report_bytes(&self) -> i64 {
        let members: usize = self
            .0
            .iter()
            .map(|(key, value)| quoted(key).len() + value.get().len() + 2)
            .sum();
        (r#"{"findings":[]}"#.len() + members) as i64
    }
}

fn quoted(text: &str) -> String {
    serde_json::to_string(text).expect("a string serializes")
}

/// Whether the value holds a long list, `depth` levels below the value being written.
fn splits(value: &RawValue, depth: usize) -> bool {
    let text = value.get();
    if text.len() < SPLIT_ITEMS * 2 {
        return false;
    }
    match text.as_bytes()[0] {
        b'[' => {
            let items = items_of(value);
            items.len() >= SPLIT_ITEMS || depth < MAX_SPLIT_DEPTH && items.iter().any(|item| splits(item, depth + 1))
        }
        b'{' => {
            depth < MAX_SPLIT_DEPTH
                && members_of(value).is_some_and(|members| members.0.iter().any(|(_, item)| splits(item, depth + 1)))
        }
        _ => false,
    }
}

fn items_of(value: &RawValue) -> Vec<&RawValue> {
    serde_json::from_str(value.get()).expect("the text of an array")
}

/// Nothing for an object with a key that has a lone surrogate, which is then written as it arrived.
fn members_of(value: &RawValue) -> Option<Members<'_>> {
    serde_json::from_str(value.get()).ok()
}

fn write_value(out: &mut impl Write, value: &RawValue) -> io::Result<()> {
    if !splits(value, 0) {
        return out.write_all(value.get().as_bytes());
    }
    if value.get().starts_with('[') {
        write_items(out, &items_of(value))
    } else if let Some(members) = members_of(value) {
        out.write_all(b"{\n")?;
        for (at, (key, item)) in members.0.iter().enumerate() {
            write_member(out, key, splits(item, 0))?;
            write_value(out, item)?;
            out.write_all(separator(at, members.0.len()))?;
        }
        out.write_all(b"}")
    } else {
        out.write_all(value.get().as_bytes())
    }
}

fn write_items(out: &mut impl Write, items: &[&RawValue]) -> io::Result<()> {
    out.write_all(b"[\n")?;
    for (at, item) in items.iter().enumerate() {
        write_value(out, item)?;
        out.write_all(separator(at, items.len()))?;
    }
    out.write_all(b"]")
}

fn write_member(out: &mut impl Write, key: &str, broken: bool) -> io::Result<()> {
    write!(out, "{}:", quoted(key))?;
    out.write_all(if broken { b"\n" } else { b"" })
}

fn separator(at: usize, length: usize) -> &'static [u8] {
    if at + 1 < length { b",\n" } else { b"\n" }
}

pub(super) struct Report<'r, 'a> {
    pub findings: &'r [&'a RawValue],
    pub sections: &'r Members<'a>,
}

impl Report<'_, '_> {
    pub(super) fn write(&self, out: &mut impl Write) -> io::Result<()> {
        let long = self.findings.len() >= SPLIT_ITEMS;
        let split = long
            || self.findings.iter().any(|finding| splits(finding, 2))
            || self.sections.0.iter().any(|(_, value)| splits(value, 1));
        if split {
            self.write_split(out, long || self.findings.iter().any(|finding| splits(finding, 1)))
        } else {
            self.write_compact(out)
        }
    }

    fn write_split(&self, out: &mut impl Write, findings_split: bool) -> io::Result<()> {
        let members = self.sections.0.len() + 1;
        out.write_all(b"{\n")?;
        write_member(out, "findings", findings_split)?;
        if findings_split {
            write_items(out, self.findings)?;
        } else {
            self.write_list(out)?;
        }
        out.write_all(separator(0, members))?;
        for (at, (key, value)) in self.sections.0.iter().enumerate() {
            write_member(out, key, splits(value, 0))?;
            write_value(out, value)?;
            out.write_all(separator(at + 1, members))?;
        }
        out.write_all(b"}")
    }

    fn write_compact(&self, out: &mut impl Write) -> io::Result<()> {
        out.write_all(br#"{"findings":"#)?;
        self.write_list(out)?;
        for (key, value) in &self.sections.0 {
            write!(out, ",{}:{}", quoted(key), value.get())?;
        }
        out.write_all(b"}")
    }

    fn write_list(&self, out: &mut impl Write) -> io::Result<()> {
        out.write_all(b"[")?;
        for (at, finding) in self.findings.iter().enumerate() {
            out.write_all(if at > 0 { b"," } else { b"" })?;
            out.write_all(finding.get().as_bytes())?;
        }
        out.write_all(b"]")
    }
}
