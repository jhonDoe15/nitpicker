//! PMD's two ways to silence a finding: `@SuppressWarnings` on a declaration around it, and a `// NOPMD` comment on
//! its line. Each suppressor that silenced a finding is remembered, for UnnecessaryWarningSuppression.
use super::tree::{PmdTree, ROOT, Value};
use super::xpath::eval::Machine;
use crate::engine::source::SourceFile;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

/// The comment text that silences a line: the request's `--suppress-marker`, else PMD's own default.
pub fn marker_of(request: &crate::engine::request::Request) -> String {
    request
        .text("--suppress-marker")
        .filter(|marker| !marker.is_empty())
        .unwrap_or("NOPMD")
        .to_string()
}

/// The javac warning names PMD also takes as silencing some of its own rules.
fn javac_name_covers(name: &str, rule: &str) -> bool {
    match name {
        "serial" => matches!(
            rule,
            "BeanMembersShouldSerialize" | "NonSerializableClass" | "MissingSerialVersionUID"
        ),
        "unused" => matches!(
            rule,
            "UnusedPrivateField"
                | "UnusedLocalVariable"
                | "UnusedPrivateMethod"
                | "UnusedFormalParameter"
                | "UnusedAssignment"
                | "SingularField"
        ),
        _ => false,
    }
}

pub fn pmd_name(value: &str) -> bool {
    value == "PMD" || value.starts_with("PMD.")
}

fn silences(value: &str, rule: &str) -> bool {
    value == "PMD" || value == "all" || value.strip_prefix("PMD.") == Some(rule) || javac_name_covers(value, rule)
}

/// PMD's order of specificity: `all`, then names of other tools, then `PMD`, then `PMD.Rule`.
fn rank(value: &str) -> u8 {
    match value {
        "all" => 0,
        "PMD" => 2,
        _ if pmd_name(value) => 3,
        _ => 1,
    }
}

/// The string values of a `@SuppressWarnings` annotation, by node.
pub struct Warning {
    pub parts: Vec<(u32, String)>,
}

pub struct Suppressions {
    /// The `//` comments that carry the marker, by line: PMD keeps one per line.
    comments: BTreeMap<usize, usize>,
    annotated: bool,
    named: RefCell<HashMap<u32, Rc<Vec<Warning>>>>,
    used_parts: RefCell<HashSet<u32>>,
    used_lines: RefCell<HashSet<usize>>,
}

impl Suppressions {
    pub fn of(file: &SourceFile, marker: &str) -> Suppressions {
        let root = file.tree.root_node();
        let mut comments = BTreeMap::new();
        let mut from = 0;
        while let Some(found) = file.text[from..].find(marker) {
            let at = from + found;
            let comment = root
                .descendant_for_byte_range(at, at + marker.len())
                .filter(|node| node.kind() == "line_comment");
            if let Some(comment) = comment {
                comments.insert(comment.start_position().row + 1, comment.start_byte());
            }
            from = at + marker.len();
        }
        Suppressions {
            comments,
            annotated: file.text.contains("SuppressWarnings"),
            named: RefCell::new(HashMap::new()),
            used_parts: RefCell::new(HashSet::new()),
            used_lines: RefCell::new(HashSet::new()),
        }
    }

    pub fn idle(&self) -> bool {
        self.comments.is_empty() && !self.annotated
    }

    /// Whether a finding of `rule` on node `id`, is silenced where it is reported; the suppressor that silences it is
    /// marked as used.
    pub fn hides(&self, machine: &Machine, id: u32, rule: &str) -> bool {
        if self.annotated && self.is_annotated_away(machine, id, rule) {
            return true;
        }
        let line = match machine.tree.attribute(machine.file, id, "BeginLine") {
            Some(Value::Whole(line)) => line as usize,
            _ => 0,
        };
        let is_marked = self.comments.contains_key(&line);
        if is_marked {
            self.used_lines.borrow_mut().insert(line);
        }
        is_marked
    }

    /// Looks at the node and all around it; on the whole file, PMD also takes the annotations of its top-level types.
    fn is_annotated_away(&self, machine: &Machine, id: u32, rule: &str) -> bool {
        let nodes = &machine.tree.nodes;
        let parent = |id: u32| Some(nodes[id as usize].parent).filter(|parent| *parent != ROOT);
        let top: &[u32] = if parent(id).is_none() {
            &nodes[id as usize].children
        } else {
            &[]
        };
        std::iter::once(id)
            .chain(top.iter().copied())
            .chain(std::iter::successors(parent(id), |at| parent(*at)))
            .any(|at| self.suppresses(machine, at, rule))
    }

    fn suppresses(&self, machine: &Machine, id: u32, rule: &str) -> bool {
        for warning in self.warnings(machine, id).iter() {
            let applicable: Vec<&(u32, String)> = warning
                .parts
                .iter()
                .filter(|(_, value)| silences(value, rule))
                .collect();
            let chosen = if applicable.iter().all(|(_, value)| pmd_name(value)) {
                let top = applicable.iter().map(|(_, value)| rank(value)).max();
                applicable.iter().rev().find(|(_, value)| Some(rank(value)) == top)
            } else {
                let bottom = applicable.iter().map(|(_, value)| rank(value)).min();
                applicable.iter().find(|(_, value)| Some(rank(value)) == bottom)
            };
            if let Some((part, _)) = chosen {
                self.used_parts.borrow_mut().insert(*part);
                return true;
            }
        }
        false
    }

    pub fn part_used(&self, part: u32) -> bool {
        self.used_parts.borrow().contains(&part)
    }

    /// The marked comments that silenced nothing: the byte offset of each.
    pub fn unused_comments(&self) -> Vec<usize> {
        let used = self.used_lines.borrow();
        self.comments
            .iter()
            .filter(|(line, _)| !used.contains(line))
            .map(|(_, byte)| *byte)
            .collect()
    }

    pub fn annotated(&self) -> bool {
        self.annotated
    }

    /// The `@SuppressWarnings` annotations a node carries, with the string values each names.
    fn warnings(&self, machine: &Machine, id: u32) -> Rc<Vec<Warning>> {
        if let Some(known) = self.named.borrow().get(&id) {
            return known.clone();
        }
        let tree = machine.tree;
        let annotations = kids(tree, id, "ModifierList").flat_map(|list| kids(tree, list, "Annotation"));
        let found = Rc::new(annotations.filter_map(|at| warning(machine, at)).collect::<Vec<_>>());
        self.named.borrow_mut().insert(id, found.clone());
        found
    }
}

fn kids<'n>(tree: &'n PmdTree, of: u32, name: &'static str) -> impl Iterator<Item = u32> + 'n {
    let kids = tree.nodes[of as usize].children.iter().copied();
    kids.filter(move |kid| tree.nodes[*kid as usize].name == name)
}

fn is_text(machine: &Machine, id: u32, key: &str, wanted: &str) -> bool {
    matches!(machine.tree.attribute(machine.file, id, key), Some(Value::Text(text)) if &*text == wanted)
}

/// A `@SuppressWarnings` annotation as PMD walks it: each value of its `value` member that is a constant string.
pub fn warning(machine: &Machine, annotation: u32) -> Option<Warning> {
    let tree = machine.tree;
    if !is_text(machine, annotation, "SimpleName", "SuppressWarnings") {
        return None;
    }
    let written = kids(tree, annotation, "ClassType").next();
    let kind = written
        .and_then(|kind| tree.nodes[kind as usize].source)
        .and_then(|kind| machine.resolver.type_node(kind));
    if kind.is_some_and(|kind| kind.erased().name() != "java.lang.SuppressWarnings") {
        return None;
    }
    let values = kids(tree, annotation, "AnnotationMemberList")
        .flat_map(|list| kids(tree, list, "MemberValuePair"))
        .filter(|pair| is_text(machine, *pair, "Name", "value"))
        .flat_map(|pair| &tree.nodes[pair as usize].children);
    let parts = values.flat_map(|value| match &tree.nodes[*value as usize] {
        list if list.name == "MemberValueArrayInitializer" => list.children.as_slice(),
        _ => std::slice::from_ref(value),
    });
    let named = parts.filter_map(|part| constant_text(machine, *part).map(|text| (*part, text)));
    Some(Warning { parts: named.collect() })
}

fn constant_text(machine: &Machine, id: u32) -> Option<String> {
    let node = &machine.tree.nodes[id as usize];
    if node.name != "StringLiteral" {
        return machine.resolver.constant_string(node.source?);
    }
    match machine.tree.attribute(machine.file, id, "ConstValue") {
        Some(Value::Text(value)) => Some(value.to_string()),
        _ => None,
    }
}
