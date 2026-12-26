//! Switches, as statements and as expressions.
use super::super::{Builder, flag, is_code};
use super::unwrapped;
use crate::engine::nodes::sitter::code_children;
use crate::engine::source::children;
use crate::java::fields::Fields;
use crate::java::pmd::switches::{Labelled, facts};
use tree_sitter::Node;

impl<'t> Builder<'_, 't> {
    pub fn switch(&mut self, parent: u32, node: Node<'t>, name: &'static str) -> u32 {
        let id = self.at(parent, name, node);
        self.condition(id, node);
        if let Some(body) = node.field("body") {
            let mut labels = Vec::new();
            for group in code_children(body) {
                labels.extend(self.switch_group(id, group));
            }
            self.switch_facts(id, node.field("condition"), &labels);
        }
        id
    }

    /// The branches of one group, a branch for each of its labels; the last one holds the statements. Returns the
    /// labels.
    fn switch_group(&mut self, switch: u32, group: Node<'t>) -> Vec<u32> {
        let is_arrow = group.kind() == "switch_rule";
        let name = if is_arrow {
            "SwitchArrowBranch"
        } else {
            "SwitchFallthroughBranch"
        };
        let mut found = Vec::new();
        let mut last = None;
        for label in code_children(group) {
            if label.kind() == "switch_label" {
                let branch = self.open(switch, name, None, label.start_byte(), label.end_byte() + 1);
                found.push(self.switch_label(branch, label));
                last = Some(branch);
            }
        }
        if let Some(branch) = last {
            self.node(branch).end = group.end_byte();
            self.branch_body(branch, group, is_arrow);
        }
        found
    }

    fn switch_label(&mut self, branch: u32, node: Node<'t>) -> u32 {
        // `case null, default` is the default label too; the grammar reads its `default` as a name.
        let is_default = |part: &Node| self.text(*part) == "default";
        let mut values = code_children(node);
        let has_default = self.text(node).trim_start().starts_with("default") || values.iter().any(is_default);
        values.retain(|part| !is_default(part));
        self.set(branch, "Default", flag(has_default));
        let id = self.at(branch, "SwitchLabel", node);
        self.set(id, "Default", flag(has_default));
        for value in values {
            self.case_value(id, value);
        }
        id
    }

    fn case_value(&mut self, label: u32, node: Node<'t>) {
        let parts = code_children(node);
        match node.kind() {
            "guard" => {
                let guard = self.at(label, "Guard", node);
                if let Some(inner) = parts.first() {
                    self.expr(guard, *inner);
                }
            }
            "pattern" | "type_pattern" | "record_pattern" => self.pattern(label, node),
            // `case String a, Integer b`, which javac rejects: the grammar keeps the first pattern in an error.
            "ERROR" if !parts.is_empty() && parts.iter().all(|part| part.kind() == "pattern") => {
                for part in parts {
                    self.pattern(label, part);
                }
            }
            _ => {
                self.expr(label, node);
            }
        }
    }

    fn branch_body(&mut self, branch: u32, group: Node<'t>, is_arrow: bool) {
        for part in children(group) {
            if part.kind() == "switch_label" || !(is_code(part) || part.kind() == ";") {
                continue;
            }
            if !is_arrow || part.kind() != "expression_statement" {
                self.stmt(branch, part);
            } else if let Some(inner) = code_children(part).first() {
                self.expr(branch, *inner);
            }
        }
    }

    /// The attributes of a switch that look at all its labels at once.
    fn switch_facts(&mut self, id: u32, tested: Option<Node<'t>>, labels: &[u32]) {
        const PATTERNS: &[&str] = &["TypePattern", "RecordPattern", "UnnamedPattern"];
        let mut labelled = Labelled::default();
        for label in labels {
            let kids = self.node(*label).children.clone();
            let name_of = |kid: &u32| self.nodes[*kid as usize].name;
            let has_pattern = kids.iter().any(|kid| PATTERNS.contains(&name_of(kid)));
            let typed = kids.iter().filter(|kid| name_of(kid) == "TypePattern");
            labelled.types.extend(typed.filter_map(|kid| self.pattern_type(*kid)));
            labelled.has_default |= self.is(*label, "Default");
            labelled.has_pattern |= has_pattern;
            labelled.count += kids.len();
            self.set(*label, "PatternLabel", flag(has_pattern));
        }
        let facts = facts(self.resolver, tested.map(unwrapped), &labelled);
        self.set(id, "DefaultCase", flag(facts.default_case));
        self.set(id, "ExhaustiveEnumSwitch", flag(facts.exhaustive_enum));
        self.set(id, "Exhaustive", flag(facts.exhaustive));
    }

    /// The type a type pattern writes.
    fn pattern_type(&self, pattern: u32) -> Option<Node<'t>> {
        let parts = self.nodes[pattern as usize].children.iter();
        let mut parts = parts.map(|part| &self.nodes[*part as usize]);
        parts.find(|part| part.name != "ModifierList")?.source
    }
}
