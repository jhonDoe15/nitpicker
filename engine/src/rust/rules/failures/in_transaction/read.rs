use super::facts::{Act, Fate, Place, Reach, Statement};
use super::flow::{Effect, Flow, Walker};
use super::follow::{Followed, Follower, Value, flags};
use super::scope::statements::{Control, Found, is_in_a_savepoint};
use super::scope::{File, Scope};
use crate::rust::rules::support::{LOOPS, View};
use std::collections::HashMap;

pub struct Reading<'a, 'f> {
    pub file: &'a File<'f>,
    pub scope: &'a Scope,
    pub is_async: bool,
    pub gives_result: bool,
}

struct Followings {
    call: u32,
    act: Act,
    found: Followed,
    fate: Fate,
    failed: Flow,
    worked: Flow,
}

pub fn place(view: &View, node: u32) -> Place {
    let (line, column) = view.place(&view.file.text, view.nodes[node as usize].start);
    Place { file: view.file.path.clone(), line, column }
}

impl Reading<'_, '_> {
    pub fn statements(&self, found: Found) -> Vec<Statement> {
        let mut effects: HashMap<u32, Effect> = HashMap::new();
        effects.extend(found.commits.iter().map(|call| (*call, Effect::Commits)));
        let undone = found.controls.iter().filter(|(_, control)| *control == Control::Undo);
        effects.extend(undone.map(|(call, _)| (*call, Effect::Stops)));
        let mut read = Vec::new();
        for (at, (call, act)) in found.statements.into_iter().enumerate().rev() {
            let is_saved = is_in_a_savepoint(&self.file.view, &found.controls, call);
            let one = self.one(call, act, is_saved, &effects);
            if matches!(one.fate, Fate::Dropped) || !self.is_at_home(call) {
                read.push(one);
                continue;
            }
            let effect = if matches!(one.act, Act::Lent(_)) { Effect::StopsWith(at) } else { Effect::Stops };
            effects.insert(call, effect);
            read.push(one);
        }
        read.reverse();
        (0..read.len()).map(|at| self.finished(&read, at)).collect()
    }

    fn is_at_home(&self, call: u32) -> bool {
        self.file.bindings.body(call).is_some_and(|body| body.node == self.scope.home)
    }

    fn one(&self, call: u32, act: Act, is_saved: bool, effects: &HashMap<u32, Effect>) -> Followings {
        let mut follower = Follower::new(self.file, self.scope.home, call);
        follower.follow(call, Value::Result);
        let found = follower.found;
        let walker = |has_failed: bool| Walker {
            file: self.file,
            scope: self.scope,
            effects,
            choices: &found.choices,
            has_failed,
            gives_result: self.gives_result,
        };
        let failed = walker(true).from(call);
        let worked = walker(false).from(call);
        let is_known = self.is_at_home(call) && !is_saved && (found.is_awaited || !self.is_async);
        let fate = if !is_known {
            Fate::Unclear
        } else if found.is_stopped {
            Fate::Stopped
        } else if found.is_passed {
            Fate::Passed
        } else if found.is_unclear {
            Fate::Unclear
        } else if found.is_told || failed.tells {
            Fate::Told
        } else if failed.commit.is_none() && !failed.returns {
            if failed.gives_error { Fate::Passed } else { Fate::Stopped }
        } else if self.is_asked(call, &found, &walker(true)) {
            Fate::Told
        } else {
            Fate::Dropped
        };
        Followings { call, act, found, fate, failed, worked }
    }

    fn is_asked(&self, call: u32, found: &Followed, walker: &Walker) -> bool {
        let flags = flags(self.file, self.scope.home, call, found).found;
        let mut asked = found.asked.iter().chain(&flags.asked).chain(flags.choices.keys());
        flags.is_passed || flags.is_stopped || flags.is_told || asked.any(|node| self.decides(*node, walker))
    }

    fn decides(&self, node: u32, walker: &Walker) -> bool {
        let view = &self.file.view;
        let commits = |inner: u32| walker.effects.get(&inner) == Some(&Effect::Commits);
        if view.kind(node) != "let_declaration" && view.below(node).any(commits) {
            return true;
        }
        let arms = view.field(node, "body").map(|body| view.children(body)).unwrap_or_default();
        let sides = ["consequence", "alternative"].into_iter().filter_map(|side| view.field(node, side));
        let values = arms.iter().filter_map(|arm| view.field(*arm, "value"));
        sides.chain(values).any(|branch| walker.run(branch, false).leaves())
    }

    fn reach(&self, flow: &Flow) -> Reach {
        let view = &self.file.view;
        let commit = flow.commit.map(|node| {
            let method = view.field(node, "function").map(|function| {
                let inner = view.field(function, "function").unwrap_or(function);
                view.field(inner, "field").unwrap_or(node)
            });
            place(view, method.unwrap_or(node))
        });
        Reach { commit, returns: flow.returns, unless: flow.unless.clone() }
    }

    fn loops_around(&self, call: u32) -> Vec<u32> {
        let view = &self.file.view;
        let outer = std::iter::successors(view.parent(call), |node| view.parent(*node));
        let inside = outer.take_while(|node| *node != self.scope.end);
        inside.filter(|node| LOOPS.contains(&view.kind(*node))).collect()
    }

    fn are_apart(&self, one: u32, other: u32) -> bool {
        let view = &self.file.view;
        let mut at = one;
        while let Some(outer) = view.parent(at) {
            if self.file.covers(outer, other) {
                let is_head =
                    |node: u32| view.field(outer, "condition").is_some_and(|head| self.file.covers(head, node));
                let is_choice = matches!(view.kind(outer), "if_expression" | "match_block");
                return is_choice && !is_head(one) && !is_head(other);
            }
            at = outer;
        }
        false
    }

    fn finished(&self, read: &[Followings], at: usize) -> Statement {
        let view = &self.file.view;
        let one = &read[at];
        let end = |node: u32| view.nodes[node as usize].end;
        let worked: Vec<u32> =
            one.found.choices.values().flat_map(|choice| choice.worked.iter().flatten().copied()).collect();
        let is_lost = |other: &Followings| {
            let is_before = end(other.call) < self.file.start(one.call);
            let only_when_worked = worked.iter().any(|branch| self.file.covers(*branch, other.call));
            !self.are_apart(one.call, other.call) && (is_before || other.fate == Fate::Dropped && !only_when_worked)
        };
        let indices = (0..read.len()).filter(|other| *other != at);
        let others = indices.filter(|other| is_lost(&read[*other])).collect();
        let loops = self.loops_around(one.call);
        let in_a_loop = |other: &usize| loops.iter().any(|around| self.file.covers(*around, read[*other].call));
        Statement {
            place: place(view, one.call),
            act: one.act.clone(),
            fate: one.fate,
            ignored: !one.found.is_used && !one.found.is_passed && !one.found.is_unclear,
            failed: self.reach(&one.failed),
            worked: self.reach(&one.worked),
            others,
            passes: (0..read.len()).filter(in_a_loop).collect(),
        }
    }
}
