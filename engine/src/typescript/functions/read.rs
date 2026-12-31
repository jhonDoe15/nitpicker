//! Reads the functions of the files of a project. An imported name stands for the module it leads to.
use crate::near::inline::Labelled;
use crate::near::text::mapped_surrogates;
use crate::near::tree::{Node, RawNode, Tree, from_unit_with, normalized, write_json};
use crate::near::units::Unit;
use crate::pass::Opened;
use crate::typescript::SharedFile;
use crate::typescript::structure::project::links::Links;
use crate::typescript::structure::reuse::modules::imports;
use serde::Deserialize;
use std::collections::HashMap;
use std::fmt::Write;
use std::sync::Arc;

type Names = HashMap<String, String>;

#[derive(Deserialize)]
struct RawUnit {
    name: String,
    start: Option<i64>,
    end: Option<i64>,
    tokens: usize,
    #[serde(rename = "final")]
    is_final: bool,
    tree: RawNode,
}

/// A function and what the caller asks back about it. Lone surrogate halves are mapped as in `near::text`.
pub struct Function {
    pub id: String,
    pub file: String,
    pub name: String,
    pub is_final: bool,
    pub tree: Tree,
    start: Option<i64>,
    end: Option<i64>,
    tokens: usize,
}

fn deserialized<'de, T: Deserialize<'de>>(line: &'de str) -> Result<T, String> {
    let mut input = serde_json::Deserializer::from_str(line);
    input.disable_recursion_limit();
    let read = T::deserialize(&mut input).map_err(|problem| problem.to_string())?;
    input.end().map_err(|problem| problem.to_string())?;
    Ok(read)
}

impl Function {
    /// The function of a unit of this file, whose imported names stand for what `names` says.
    fn of(unit: &Unit, file: &str, names: &Names) -> Function {
        Function {
            id: format!("{file}#{}", unit.name),
            file: file.to_string(),
            name: unit.name.clone(),
            is_final: unit.is_final,
            tree: from_unit_with(&unit.tree, names),
            start: unit.start.map(i64::from),
            end: unit.end.map(i64::from),
            tokens: unit.tokens,
        }
    }

    pub fn reportable(&self) -> crate::near::report::Read {
        crate::near::report::Read {
            file: self.file.clone(),
            name: self.name.clone(),
            start: self.start.unwrap_or_default(),
            end: self.end.unwrap_or_default(),
            tokens: i64::try_from(self.tokens).unwrap_or(i64::MAX),
            is_final: self.is_final,
            tree: self.tree.clone(),
        }
    }

    pub fn labelled(&self) -> Labelled<'_> {
        Labelled {
            file: &self.file,
            name: &self.name,
            is_final: self.is_final,
            tree: &self.tree,
        }
    }

    pub fn json(&self) -> String {
        let mut line = String::from("{\"file\":");
        crate::near::tree::json_text(&mut line, Some(&self.file));
        line.push_str(",\"name\":");
        crate::near::tree::json_text(&mut line, Some(&self.name));
        for (field, value) in [("start", self.start), ("end", self.end)] {
            if let Some(value) = value {
                write!(line, ",\"{field}\":{value}").expect("write");
            }
        }
        write!(
            line,
            ",\"tokens\":{},\"final\":{},\"tree\":",
            self.tokens, self.is_final
        )
        .expect("write");
        write_json(&mut line, &self.tree);
        line.push('}');
        line
    }
}

/// Whether a text of the file may hold half of a surrogate pair: as an escape, or as an astral character cut in two.
fn may_hold_halves(text: &str) -> bool {
    text.bytes().any(|byte| byte >= 0xf0) || text.contains("\\u") || text.contains("&#")
}

fn named(node: &Tree, names: &Names) -> Tree {
    let children = node.children.iter().map(|child| named(child, names)).collect();
    let is_free = node.binding.as_deref() == Some("free");
    let name = node
        .text
        .as_deref()
        .filter(|_| is_free)
        .and_then(|text| names.get(text));
    Arc::new(Node {
        children,
        value: name.map(|name| name.as_str().into()).or_else(|| node.value.clone()),
        ..Node::clone(node)
    })
}

fn functions_with_halves(file: &SharedFile, display: &str, names: &Names) -> Result<Vec<Function>, String> {
    let mapped = |json: String| mapped_surrogates(&file.halves.json(json)).into_owned();
    let names: Names = deserialized(&mapped(serde_json::to_string(names).expect("json")))?;
    let display: String = deserialized(&mapped(serde_json::to_string(display).expect("json")))?;
    let written = file.units().iter().map(|unit| {
        let unit: RawUnit = deserialized(&mapped(serde_json::to_string(unit.as_ref()).expect("json")))?;
        Ok(Function {
            id: format!("{display}#{}", unit.name),
            file: display.clone(),
            name: unit.name,
            is_final: unit.is_final,
            tree: named(&normalized(unit.tree), &names),
            start: unit.start,
            end: unit.end,
            tokens: unit.tokens,
        })
    });
    written.collect()
}

fn functions_of(display: &str, links: &Links, opened: &Opened) -> Result<Vec<Function>, String> {
    let bytes = opened.bytes().map_err(ToString::to_string)?;
    let text = String::from_utf8_lossy(bytes);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    opened.script(text, |file| {
        if !file.has_tree {
            return Ok(Vec::new());
        }
        let names = links.names(&imports(file), display);
        if may_hold_halves(text) {
            return functions_with_halves(file, display, &names);
        }
        let functions = file.units().iter().map(|unit| Function::of(unit, display, &names));
        Ok(functions.collect())
    })
}

/// The functions of a file of the project, none for one without a syntax tree: the metrics of the same run name it.
pub fn functions(file: &str, links: &Links, opened: &Opened) -> Result<Vec<Function>, String> {
    let read = crate::engine::guard::file(super::COMMAND, file, || functions_of(file, links, opened));
    read.and_then(|read| read).map_err(|reason| format!("{file}: {reason}"))
}
