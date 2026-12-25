//! `require-atomic-updates`: ESLint's core rule of 10.9.1 as it runs on the code path analysis, then our filter on
//! its reports (`rules/wrapped/require-atomic-updates.mts`), and no report for restoring a saved value.
mod filter;
mod globals;
pub(crate) mod patterns;
mod references;
mod restores;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::code_path::segments::{Graph, SegmentId};
use crate::typescript::rules::support::code_path::{Listener, walk};
use crate::typescript::rules::support::view::Node;
use references::{References, Var, function_of};
use std::collections::{HashMap, HashSet};

const RULE: &str = "require-atomic-updates";
const FUNCTIONS: [&str; 3] = ["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"];

/// A code path on the stack: the async or generator function whose references the rule checks, if it is one, and
/// the segments the path is in.
struct Frame<'v> {
    function: Option<Node<'v>>,
    current: Vec<SegmentId>,
}

/// `SegmentInfo`: the variables read on a segment since the last `await` or `yield`, and those read before it.
#[derive(Default, Clone)]
struct Info {
    fresh: HashSet<Var>,
    outdated: HashSet<Var>,
}

struct Report<'v> {
    node: Node<'v>,
    var: Var,
    whole: bool,
}

struct Rule<'r, 'a, 's> {
    references: &'r References<'a, 's>,
    allow_properties: bool,
    stack: Vec<Frame<'s>>,
    info: HashMap<SegmentId, Info>,
    assignments: HashMap<u32, Vec<(Node<'s>, Var)>>,
    reports: Vec<Report<'s>>,
}

/// esquery's `:expression`.
fn is_expression(node: Node) -> bool {
    let kind = node.kind();
    kind.ends_with("Expression")
        || kind.ends_with("Literal")
        || (kind == "Identifier" && !node.parent().is_some_and(|parent| parent.is("MetaProperty")))
        || kind == "MetaProperty"
}

impl<'s> Rule<'_, '_, 's> {
    fn frame(&mut self) -> &mut Frame<'s> {
        self.stack.last_mut().expect("code path")
    }

    fn identifier(&mut self, node: Node<'s>) {
        let Some(function) = self.frame().function else { return };
        if function_of(node) != Some(function) {
            return;
        }
        let Some(entry) = self.references.entry(node) else {
            return;
        };
        let assigned = entry
            .write_expr
            .and_then(|written| written.parent().map(|parent| (written, parent)));
        let plain = assigned.is_some_and(|(_, parent)| parent.text("operator").as_deref() == Some("="));
        if entry.read && !plain {
            for segment in &self.stack.last().expect("code path").current {
                if let Some(info) = self.info.get_mut(segment) {
                    info.fresh.insert(entry.var);
                    info.outdated.remove(&entry.var);
                }
            }
        }
        let member_access = node.parent().is_some_and(|parent| parent.is("MemberExpression"));
        if let Some((written, parent)) = assigned
            && parent.node("right") == Some(written)
            && !self.references.is_local_without_escape(entry.var, member_access)
        {
            self.assignments
                .entry(written.index)
                .or_default()
                .push((node, entry.var));
        }
    }

    fn expression_exit(&mut self, node: Node<'s>) {
        let current = self.frame().current.clone();
        if node.is("AwaitExpression") || node.is("YieldExpression") {
            for segment in &current {
                if let Some(info) = self.info.get_mut(segment) {
                    let fresh = std::mem::take(&mut info.fresh);
                    info.outdated.extend(fresh);
                }
            }
        }
        let Some(assigned) = self.assignments.remove(&node.index) else {
            return;
        };
        let Some(parent) = node.parent() else { return };
        for (identifier, var) in assigned {
            let outdated = current
                .iter()
                .any(|segment| self.info.get(segment).is_some_and(|info| info.outdated.contains(&var)));
            if !outdated {
                continue;
            }
            let whole = parent.node("left") == Some(identifier);
            if whole || !self.allow_properties {
                self.reports.push(Report {
                    node: parent,
                    var,
                    whole,
                });
            }
        }
    }
}

impl<'s> Listener<'s> for Rule<'_, '_, 's> {
    fn code_path_start(&mut self, node: Node<'s>) {
        let resumable = FUNCTIONS.contains(&node.kind()) && (node.flag("async") || node.flag("generator"));
        self.stack.push(Frame {
            function: resumable.then_some(node),
            current: Vec::new(),
        });
    }

    fn code_path_end(&mut self, _node: Node<'s>) {
        self.stack.pop();
    }

    fn segment_start(&mut self, segment: SegmentId, reachable: bool, graph: &Graph) {
        if reachable && self.frame().function.is_some() {
            let mut info = Info::default();
            for prev in &graph.segment(segment).prev {
                if let Some(before) = self.info.get(prev) {
                    info.outdated.extend(before.outdated.iter().copied());
                    info.fresh.extend(before.fresh.iter().copied());
                }
            }
            self.info.insert(segment, info);
        }
        self.frame().current.push(segment);
    }

    fn segment_end(&mut self, segment: SegmentId, _reachable: bool) {
        self.frame().current.retain(|held| *held != segment);
    }

    fn enter(&mut self, node: Node<'s>) {
        if node.is("Identifier") {
            self.identifier(node);
        }
    }

    fn leave(&mut self, node: Node<'s>) {
        if self.frame().function.is_some() && is_expression(node) {
            self.expression_exit(node);
        }
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let resumable = view
        .nodes()
        .any(|node| FUNCTIONS.contains(&node.kind()) && (node.flag("async") || node.flag("generator")));
    if !resumable {
        return;
    }
    let configured: Vec<String> = context
        .setting(&format!("{RULE}.globals"))
        .map(|names| {
            names
                .split(',')
                .filter(|name| !name.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let allow_properties = context.setting(&format!("{RULE}.allowProperties")) == Some("true");
    let references = References::of(context.semantic, scopes, view, &configured);
    let mut rule = Rule {
        references: &references,
        allow_properties,
        stack: Vec::new(),
        info: HashMap::new(),
        assignments: HashMap::new(),
        reports: Vec::new(),
    };
    walk(view.program(), &mut rule);
    let reports = std::mem::take(&mut rule.reports);
    for Report { node, var, whole } in reports {
        let plain = node.is("AssignmentExpression") && node.text("operator").as_deref() == Some("=");
        if plain
            && (!filter::reads_written_location(node, &references) || restores::restores_saved_value(node, &references))
        {
            continue;
        }
        let name = references.name(var);
        let message = if whole {
            format!("Possible race condition: `{name}` might be reassigned based on an outdated value of `{name}`.")
        } else {
            let left = node
                .node("left")
                .map(|left| context.file.slice(left.start(), left.end()))
                .unwrap_or_default();
            format!("Possible race condition: `{left}` might be assigned based on an outdated state of `{name}`.")
        };
        context.report_range(RULE, node.start(), Some(node.end()), message);
    }
}
