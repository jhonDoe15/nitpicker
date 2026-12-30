//! Which props code outside a component reads: from an element of it, or through its type.
use super::Analysis;
use super::element_types::{is_used_otherwise, may_be_element};
use super::given::{settle_exported, settle_given};
use super::imports::symbols_ahead;
use super::loads::Loads;
use super::markers::settle_markers;
use super::origins::Origins;
use super::reads::Reads;
use super::resolve::{referenced_symbol, target_of_symbol};
use super::sites::{Elements, OpenRead, components_around};
use super::taken::element_reads;
use super::targets::in_documentation;
use crate::typescript::types::nodes::{NodeTable, ROOT};
use crate::typescript::types::tables::kind as K;
use std::collections::{HashMap, HashSet};

/// What the project reads of its components from outside them.
#[derive(Default)]
pub struct OutsideReads {
    pub elements: Elements,
    /// Targets whose own type another type is made of (`ComponentProps<typeof Part>`).
    typed: HashSet<usize>,
    taken: Vec<Taken>,
    /// What code reads of the elements of a target, where all elements it can get are known.
    read: HashMap<usize, Reads>,
    /// Any element of the project, by the server's name for it: its type is the type of all elements.
    pub sample: Option<String>,
}

/// A place that takes the props out of a value.
struct Taken {
    path: String,
    node: u32,
    /// The expression or pattern that stands for the value.
    owner: u32,
    reads: Reads,
}

/// Adds what the code of a file reads of the elements it is given.
pub fn note_element_reads(analysis: &mut Analysis, path: &str, table: &NodeTable, nodes: &[u32]) {
    for node in nodes.iter().copied() {
        if let Some((owner, reads)) = element_reads(table, node) {
            analysis.registry.outside.taken.push(Taken {
                path: path.to_string(),
                node,
                owner,
                reads,
            });
        }
    }
}

/// Finds the components whose elements each noted read can meet. One whose elements come from code that is not followed
/// may read the props of any element.
pub fn settle_element_reads(analysis: &mut Analysis) -> Result<(), String> {
    let mut origins: Option<Origins> = None;
    let mut open = Vec::new();
    for Taken {
        path,
        node,
        owner,
        reads,
    } in std::mem::take(&mut analysis.registry.outside.taken)
    {
        if !may_be_element(analysis, &path, owner)? {
            continue;
        }
        if origins.is_none() {
            origins = Some(Origins::of_project(analysis)?);
        }
        let Some(known) = &mut origins else { continue };
        let targets = known.targets_of(analysis, &path, owner)?;
        for target in &targets.known {
            analysis.registry.outside.read.entry(*target).or_default().merge(&reads);
        }
        if targets.is_open && (!targets.known.is_empty() || !is_used_otherwise(analysis, &path, owner)?) {
            let table = analysis.table(&path)?;
            open.push((path, components_around(&table, node), reads));
        }
    }
    if !open.is_empty() {
        note_open_reads(analysis, open)?;
    }
    if !analysis.registry.outside.elements.exported.is_empty() {
        let mut origins = match origins {
            Some(origins) => origins,
            None => Origins::of_project(analysis)?,
        };
        settle_exported(analysis, &mut origins)?;
    }
    settle_given(analysis)
}

fn note_open_reads(analysis: &mut Analysis, open: Vec<(String, Vec<String>, Reads)>) -> Result<(), String> {
    let loads = Loads::of_project(analysis)?;
    for (path, components, reads) in open {
        let loaders = loads.loaders_of(&path);
        let targets = analysis
            .registry
            .targets
            .iter()
            .filter(|target| loaders.contains(&target.file_name));
        let nearby = targets.map(|target| target.name.clone()).collect();
        analysis.registry.outside.elements.note(OpenRead {
            reads,
            components,
            loaders,
            nearby,
        });
    }
    Ok(())
}

/// The files that are part of the program itself, not of its tests.
pub fn production_files(analysis: &Analysis) -> Vec<String> {
    let files = analysis
        .files
        .iter()
        .filter(|path| analysis.input.files[*path].role == "production");
    files.cloned().collect()
}

/// Adds the targets whose type a file takes, among the names that `may_be_target` lets through.
pub fn note_typed_targets(
    analysis: &mut Analysis,
    path: &str,
    table: &NodeTable,
    may_be_target: impl Fn(u32) -> bool,
) -> Result<(), String> {
    let named: Vec<u32> = (ROOT..table.count())
        .filter(|node| matches!(table.kind(*node), K::TYPE_QUERY | K::IMPORT_TYPE))
        .filter(|node| !in_documentation(table, *node))
        .filter_map(|node| match table.kind(node) {
            K::TYPE_QUERY => table.child(node, "exprName"),
            K::IMPORT_TYPE => table.child(node, "qualifier"),
            _ => None,
        })
        .filter(|name| may_be_target(*name))
        .filter_map(|name| {
            if table.kind(name) == K::QUALIFIED_NAME {
                table.child(name, "right")
            } else {
                Some(name)
            }
        })
        .collect();
    symbols_ahead(analysis, path, &named);
    for name in named {
        let symbol = referenced_symbol(analysis, path, table, name)?;
        let target = target_of_symbol(analysis, symbol.as_deref());
        analysis.registry.outside.typed.extend(target);
    }
    Ok(())
}

/// Keeps a member unread only when nothing outside its component reads it either.
pub fn settle(analysis: &mut Analysis) -> Result<(), String> {
    let known: HashSet<String> = analysis
        .registry
        .targets
        .iter()
        .map(|target| target.name.clone())
        .collect();
    settle_markers(analysis, &known)?;
    let registry = &mut analysis.registry;
    let mut read_elsewhere: HashMap<String, bool> = HashMap::new();
    for (index, target) in registry.targets.iter_mut().enumerate() {
        for member in &mut target.members {
            member.unread &= !registry.outside.typed.contains(&index)
                && !registry
                    .outside
                    .read
                    .get(&index)
                    .is_some_and(|reads| reads.may_read(&member.name))
                && !registry.outside.elements.may_read(index, &member.name, &known);
            *read_elsewhere.entry(member.declaration.clone()).or_default() |= !member.unread;
        }
    }
    for member in registry.targets.iter_mut().flat_map(|target| &mut target.members) {
        member.unread &= !read_elsewhere[&member.declaration];
    }
    Ok(())
}
