mod conditions;
mod home;
mod paths;

use super::typed::{Opened, Project, Values, in_test, module_at};
use crate::engine::report;
use crate::engine::source::{SourceFile, walk};
use crate::repeated::{self, Key, Site};
use conditions::Reader;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use tree_sitter::Node;

const EXAMPLES: &str = "examples";

fn written(file: &SourceFile, node: Node) -> String {
    let (mut text, mut from) = (String::new(), node.start_byte());
    walk(node, |inner| {
        if inner.kind().ends_with("comment") {
            text.push_str(&file.text[from..inner.start_byte()]);
            from = inner.end_byte();
        }
    });
    text.push_str(&file.text[from..node.end_byte()]);
    repeated::written(&text)
}

pub fn sites(opened: &Opened, project: &Project) -> Vec<(Key, Site)> {
    let Opened { file, shown, model, .. } = opened;
    if shown.split('/').any(|folder| folder == EXAMPLES) {
        return Vec::new();
    }
    let reader = Reader {
        file,
        values: Values::new(file, model, project),
    };
    let mut found = Vec::new();
    walk(file.tree.root_node(), |node| {
        let Some(condition) = reader.condition(node).filter(|_| !in_test(file, node)) else {
            return;
        };
        let (line, column) = repeated::place(&file.text, node);
        let site = Site {
            file: (*shown).to_string(),
            line,
            column,
            written: written(file, node),
            negated: condition.negated,
            home: condition.home,
            area: module_at(file, node),
        };
        found.push(((condition.subject, condition.atoms), site));
    });
    found
}

pub fn rows(sites: Vec<(Key, Site)>, project: &Project) -> Vec<Value> {
    let mut grouped: BTreeMap<Key, Vec<Site>> = BTreeMap::new();
    for (key, site) in sites {
        grouped.entry(key).or_default().push(site);
    }
    let named = |id: &str| {
        project
            .shapes
            .get(id)
            .map_or(id.to_string(), |shape| shape.name.clone())
    };
    repeated::findings(grouped, named)
        .iter()
        .map(|it| {
            let data = Map::from_iter([("subject".to_string(), json!(it.symbol))]);
            report::finding(&it.file, &it.rule, (it.line, it.column), None, &it.message, data)
        })
        .collect()
}
