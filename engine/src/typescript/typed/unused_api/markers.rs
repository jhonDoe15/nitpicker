//! Which props with a fixed value the parent of an element may read as markers: none when the parent only styles a tag
//! of the page, and none that the code of the library that it comes from never names.
use super::Analysis;
use super::packages::{Packages, package_of};
use super::placement::{Placement, is_component_name};
use super::resolve::referenced_symbol;
use super::sites::parent_tag;
use super::syntax::text;
use crate::typescript::types::nodes::{NodeTable, parse_handle};
use crate::typescript::types::tables::kind as K;
use std::collections::HashSet;
use std::rc::Rc;

/// How many components are followed that style another component.
const STYLED: usize = 5;

/// What a parent is made of.
enum Parent {
    /// A tag of the page, which reads no props of its children.
    Tag,
    /// A component of the package in this folder.
    Package(String),
    Unknown,
}

/// What `styled.div` and `styled(Part).attrs(...)` make a component of; none when it is no such call.
fn styled_from(table: &NodeTable, value: u32) -> Option<Option<u32>> {
    let mut at = match table.kind(value) {
        K::TAGGED_TEMPLATE_EXPRESSION => table.child(value, "tag")?,
        K::CALL_EXPRESSION => value,
        _ => return None,
    };
    let is_styled = |node: u32| table.kind(node) == K::IDENTIFIER && text(table, node) == "styled";
    loop {
        let inner = table.child(at, "expression")?;
        if is_styled(inner) {
            return match table.kind(at) {
                K::PROPERTY_ACCESS_EXPRESSION => Some(None),
                K::CALL_EXPRESSION => {
                    let base = table.listed(at, "arguments").first().copied()?;
                    Some((table.kind(base) != K::STRING_LITERAL).then_some(base))
                }
                _ => None,
            };
        }
        at = inner;
    }
}

fn parent_of(analysis: &mut Analysis, path: &str, tag: u32) -> Result<Parent, String> {
    let mut at = (path.to_string(), tag);
    for _ in 0..STYLED {
        let table = analysis.table(&at.0)?;
        let is_name = matches!(table.kind(at.1), K::IDENTIFIER | K::PROPERTY_ACCESS_EXPRESSION);
        let symbol = if is_name { referenced_symbol(analysis, &at.0, &table, at.1)? } else { None };
        let declaration = symbol.and_then(|symbol| symbol.declarations.first().cloned());
        let Some((node, _, path)) = declaration.as_deref().and_then(parse_handle) else { return Ok(Parent::Unknown) };
        if let Some(package) = package_of(path) {
            return Ok(Parent::Package(package.to_string()));
        }
        if !analysis.input.files.contains_key(path) {
            return Ok(Parent::Unknown);
        }
        let table = analysis.table(path)?;
        match table.child(node, "initializer").and_then(|value| styled_from(&table, value)) {
            Some(None) => return Ok(Parent::Tag),
            Some(Some(base)) => at = (path.to_string(), base),
            None => return Ok(Parent::Unknown),
        }
    }
    Ok(Parent::Unknown)
}

/// Takes the props off the markers of each element that its parent cannot read.
pub fn settle_markers(analysis: &mut Analysis, known: &HashSet<String>) -> Result<(), String> {
    let mut packages = Packages::default();
    let mut sites = std::mem::take(&mut analysis.registry.outside.elements.sites);
    for (target, sites) in &mut sites {
        let members = analysis.registry.targets[*target].members.iter();
        let unread: Vec<String> = members.filter(|member| member.unread).map(|member| member.name.clone()).collect();
        for site in sites {
            let is_open = site.placement != Placement::Held
                && site.parent().is_some_and(|tag| is_component_name(tag) && !known.contains(tag))
                && unread.iter().any(|prop| site.fixed.contains(prop));
            if !is_open {
                continue;
            }
            let table = analysis.table(&site.path)?;
            let Some(tag) = parent_tag(&table, site.node) else { continue };
            match parent_of(analysis, &site.path, tag)? {
                Parent::Tag => site.fixed = Rc::default(),
                Parent::Package(folder) => {
                    let mut fixed = (*site.fixed).clone();
                    fixed.retain(|prop| packages.may_name(&folder, prop));
                    site.fixed = Rc::new(fixed);
                }
                Parent::Unknown => {}
            }
        }
    }
    analysis.registry.outside.elements.sites = sites;
    Ok(())
}
