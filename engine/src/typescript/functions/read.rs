//! Reads the functions of a request: from the files it names, with the caller's value for every imported name, or as
//! the caller gives them.
use crate::near::inline::Labelled;
use crate::near::text::mapped_surrogates;
use crate::near::tree::{Node, RawNode, Tree, from_unit, normalized, write_json};
use crate::near::units::Unit;
use crate::typescript::structure::reuse::units::units;
use crate::typescript::{ParsedFile, tree, with_parsed};
use serde::Deserialize;
use std::collections::HashMap;
use std::fmt::Write;
use std::sync::Arc;

type Names = HashMap<String, String>;

#[derive(Deserialize)]
#[serde(untagged)]
enum Source {
    File {
        path: String,
        display: String,
        names: Names,
    },
    Unit {
        unit: RawUnit,
    },
}

#[derive(Deserialize)]
struct RawUnit {
    file: String,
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

impl From<RawUnit> for Function {
    fn from(unit: RawUnit) -> Function {
        Function {
            id: format!("{}#{}", unit.file, unit.name),
            file: unit.file,
            name: unit.name,
            is_final: unit.is_final,
            tree: normalized(unit.tree),
            start: unit.start,
            end: unit.end,
            tokens: unit.tokens,
        }
    }
}

impl From<Unit> for Function {
    fn from(unit: Unit) -> Function {
        Function {
            id: unit.id,
            file: unit.file,
            name: unit.name,
            is_final: unit.is_final,
            tree: from_unit(&unit.tree),
            start: unit.start.map(i64::from),
            end: unit.end.map(i64::from),
            tokens: unit.tokens,
        }
    }
}

impl Function {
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

fn functions_with_halves(file: &ParsedFile, display: &str, names: &Names) -> Result<Vec<Function>, String> {
    let nodes = tree::Tree::of(file.program);
    let written = units(file, &nodes, display, &Names::new()).into_iter().map(|unit| {
        let line = file.halves.json(serde_json::to_string(&unit).expect("json"));
        let unit: RawUnit = deserialized(&mapped_surrogates(&line))?;
        let function = Function::from(unit);
        Ok(Function {
            tree: named(&function.tree, names),
            ..function
        })
    });
    written.collect()
}

fn functions_of(path: &str, display: &str, names: &Names) -> Result<Vec<Function>, String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let text = String::from_utf8_lossy(&bytes);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    with_parsed(path, text, |file| {
        if file.panicked {
            return Err(file.errors.join("; "));
        }
        if may_hold_halves(text) {
            return functions_with_halves(file, display, names);
        }
        let nodes = tree::Tree::of(file.program);
        Ok(units(file, &nodes, display, names)
            .into_iter()
            .map(Function::from)
            .collect())
    })
}

/// The functions one line of the request stands for.
pub fn functions(line: &str) -> Result<Vec<Function>, String> {
    match deserialized(&mapped_surrogates(line))? {
        Source::Unit { unit } => Ok(vec![unit.into()]),
        Source::File { path, display, names } => {
            let read = || functions_of(&path, &display, &names);
            let read = crate::engine::guard::file("typescript-functions", &display, read);
            read.and_then(|read| read)
                .map_err(|reason| format!("{display}: {reason}"))
        }
    }
}
