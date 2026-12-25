mod alike;
mod conversions;
mod declared;
mod members;
mod words;

use crate::engine::source::{ParentTable, SourceFile};
use crate::near::units::{Named, TreeNode, Unit};
use rayon::prelude::*;
use std::collections::HashMap;
use words::{MARK, Sites};
pub use words::{Reader, places_any, rendered};

pub struct Read {
    pub units: Vec<Unit>,
    sites: Sites,
}

pub fn read(file: &SourceFile, display: &str) -> Read {
    let _parents = ParentTable::of(file.tree.root_node());
    let reader = Reader::of(file);
    let mut units = super::units::placed_units(file, display, Some(&reader));
    let mut converting = HashMap::new();
    crate::engine::source::walk(file.tree.root_node(), |node| {
        if node.kind() == "function_item" {
            if let Some(found) = conversions::conversion(&reader, node) {
                converting.insert(node.start_position().row as u32 + 1, found);
            }
        }
    });
    for unit in &mut units {
        unit.converts = unit.start.and_then(|line| converting.remove(&line));
    }
    Read {
        units,
        sites: reader.sites.take(),
    }
}

fn settled(item: &mut Option<String>, first: &HashMap<String, String>) {
    if let Some(text) = item.as_mut().filter(|text| text.contains(MARK)) {
        let parts = text.split(MARK).enumerate();
        let settled = parts.map(|(at, part)| {
            if at % 2 == 1 {
                first.get(part).map_or(part, String::as_str)
            } else {
                part
            }
        });
        *text = settled.collect();
    }
}

fn settle_tree(node: &mut TreeNode, first: &HashMap<String, String>) {
    settled(&mut node.item, first);
    node.children.iter_mut().for_each(|child| settle_tree(child, first));
}

pub fn settle(files: &mut [&mut Read]) {
    let mut sites = Sites::new();
    files
        .iter_mut()
        .for_each(|file| sites.extend(std::mem::take(&mut file.sites)));
    let first = alike::representatives(sites);
    files.par_iter_mut().flat_map(|file| &mut file.units).for_each(|unit| {
        settle_tree(&mut unit.tree, &first);
        if let Some(converts) = &mut unit.converts {
            let named: [&mut Named; 2] = [&mut converts.from, &mut converts.to];
            named.into_iter().for_each(|named| settled(&mut named.item, &first));
        }
    });
}
