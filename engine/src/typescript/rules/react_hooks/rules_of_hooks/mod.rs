//! `react-hooks/rules-of-hooks` of `eslint-plugin-react-hooks` 7.1.1 (`RulesOfHooks.ts`): hooks called
//! conditionally, in loops, after an early return, outside components and hooks, and `useEffectEvent` functions
//! that leave the component. It runs on ESLint's code path analysis, as the plugin's own copy of it does.
mod effect_events;
pub mod exemptions;
mod names;
mod paths;
mod reports;

use super::scopes::Tree;
use crate::typescript::rules::Context;
use crate::typescript::rules::support::code_path::segments::{Graph, SegmentId};
use crate::typescript::rules::support::code_path::{Ends, Listener, walk_bundled};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use names::{is_hook, is_use_effect_event, without_react_namespace};
use std::collections::HashSet;

pub const RULE: &str = "react-hooks/rules-of-hooks";

pub struct Report<'v> {
    pub node: Node<'v>,
    pub message: String,
}

struct Rule<'r, 'a, 's> {
    context: &'r Context<'a, 's>,
    scopes: &'r Scopes<'a, 's>,
    tree: Tree,
    hooks: Vec<Vec<(SegmentId, Vec<Node<'s>>)>>,
    segments: Vec<SegmentId>,
    effect_functions: HashSet<u32>,
    last_effect: Option<Node<'s>>,
    reports: Vec<Report<'s>>,
    too_deep: bool,
    crashed: bool,
}

const EFFECTS: [&str; 3] = ["useEffect", "useLayoutEffect", "useInsertionEffect"];

impl<'s> Rule<'_, '_, 's> {
    fn call(&mut self, node: Node<'s>) {
        let Some(callee) = node.node("callee") else { return };
        if is_hook(callee) {
            let Some(current) = self.segments.last().copied() else {
                self.crashed = true;
                return;
            };
            let map = self.hooks.last_mut().expect("code path");
            match map.iter_mut().find(|(segment, _)| *segment == current) {
                Some((_, hooks)) => hooks.push(callee),
                None => map.push((current, vec![callee])),
            }
        }
        let bare = without_react_namespace(callee);
        let effect = bare.is("Identifier") && bare.name().is_some_and(|name| EFFECTS.contains(&name.as_ref()));
        if (effect || is_use_effect_event(bare)) && !node.nodes("arguments").is_empty() {
            self.last_effect = Some(node);
        }
        let parent = node.parent().map(|parent| parent.kind());
        if is_use_effect_event(bare) && !matches!(parent, Some("VariableDeclarator" | "ExpressionStatement")) {
            self.reports.push(Report {
                node,
                message: effect_events::message(None, false),
            });
        }
    }

    fn identifier(&mut self, node: Node<'s>) {
        if self.last_effect.is_none() && self.effect_functions.contains(&node.index) {
            let text = self.context.file.slice(node.start(), node.end()).to_string();
            let called = node.parent().is_some_and(|parent| parent.is("CallExpression"));
            self.reports.push(Report {
                node,
                message: effect_events::message(Some(&text), called),
            });
        }
    }
}

impl<'s> Listener<'s> for Rule<'_, '_, 's> {
    fn code_path_start(&mut self, _node: Node<'s>) {
        self.hooks.push(Vec::new());
    }

    fn code_path_ended(&mut self, node: Node<'s>, ends: &Ends, graph: &Graph) {
        let hooks = self.hooks.pop().expect("code path");
        if hooks.is_empty() {
            return;
        }
        let found = reports::of_path(self.context, node, &hooks, ends, graph);
        self.too_deep |= found.is_none();
        self.reports.extend(found.unwrap_or_default());
    }

    /// The plugin's analyzer announces only reachable segments, so a hook in unreachable code counts as called on
    /// the last reachable segment still open, possibly one of an enclosing code path.
    fn segment_start(&mut self, segment: SegmentId, reachable: bool, _graph: &Graph) {
        if reachable {
            self.segments.push(segment);
        }
    }

    fn segment_end(&mut self, _segment: SegmentId, reachable: bool) {
        if reachable {
            self.segments.pop();
        }
    }

    fn enter(&mut self, node: Node<'s>) {
        match node.kind() {
            "CallExpression" => self.call(node),
            "Identifier" => self.identifier(node),
            _ => {}
        }
        if (node.is("FunctionDeclaration") || node.is("ArrowFunctionExpression"))
            && names::is_inside_component_or_hook(node)
        {
            effect_events::record(self.scopes, self.tree, node, &mut self.effect_functions);
        }
    }

    fn leave(&mut self, node: Node<'s>) {
        if self.last_effect == Some(node) {
            self.last_effect = None;
        }
    }
}

/// The reports, or `None` when a count ran deeper than ESLint's stack would let it, or the plugin would throw on a
/// hook it finds on no reachable segment.
pub fn reports<'s>(context: &Context<'_, 's>, tree: Tree) -> Option<Vec<Report<'s>>> {
    let (view, scopes) = context.estree?;
    let mut rule = Rule {
        context,
        scopes,
        tree,
        hooks: Vec::new(),
        segments: Vec::new(),
        effect_functions: HashSet::new(),
        last_effect: None,
        reports: Vec::new(),
        too_deep: false,
        crashed: false,
    };
    walk_bundled(view.program(), &mut rule);
    (!rule.too_deep && !rule.crashed).then_some(rule.reports)
}
