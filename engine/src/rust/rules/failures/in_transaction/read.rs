use super::facts::{Act, Control, Doubt, Fate, Place, Reach, Statement};
use super::flow::{Effect, Flow, Known, Onward, Walker};
use super::follow::{Followed, Follower, Value, answers, flags};
use super::scope::statements::{Found, is_in_a_savepoint};
use super::scope::{File, Scope};
use crate::rust::rules::support::{LOOPS, View, callee};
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
    is_saved: bool,
}

pub fn place(view: &View, node: u32) -> Place {
    let (line, column) = view.place(&view.file.text, view.nodes[node as usize].start);
    Place {
        file: view.file.path.clone(),
        line,
        column,
    }
}

impl Reading<'_, '_> {
    pub fn statements(&self, found: Found) -> Vec<Statement> {
        let mut effects: HashMap<u32, Effect> = HashMap::new();
        effects.extend(found.commits.iter().map(|call| (*call, Effect::Commits)));
        let undone = found.controls.iter().filter(|(_, control)| *control == Control::Undo);
        effects.extend(undone.map(|(call, _)| (*call, Effect::Stops)));
        let mut read = Vec::new();
        let mut kept: Vec<u32> = found
            .controls
            .iter()
            .filter(|one| one.1 != Control::Undo)
            .map(|one| one.0)
            .collect();
        for (at, (call, act)) in found.statements.into_iter().enumerate().rev() {
            while let Some(control) = kept.pop_if(|control| self.file.start(*control) > self.file.start(call)) {
                if self.is_at_home(control) && self.one(control, Act::Opaque, false, &effects).fate == Fate::Passed {
                    effects.insert(control, Effect::Stops);
                }
            }
            let is_saved = is_in_a_savepoint(&self.file.view, &found.controls, call);
            let one = self.one(call, act, is_saved, &effects);
            let is_lent = matches!(one.act, Act::Lent(_));
            if matches!(one.fate, Fate::Dropped) && !is_lent || !self.is_at_home(call) {
                read.push(one);
                continue;
            }
            let effect = if is_lent { Effect::StopsWith(at) } else { Effect::Stops };
            effects.insert(call, effect);
            read.push(one);
        }
        read.reverse();
        let commits: Vec<u32> = found.commits;
        let onward = Onward {
            file: self.file,
            scope: self.scope,
            commits: &commits,
        };
        (0..read.len()).map(|at| self.finished(&read, at, &onward)).collect()
    }

    fn is_at_home(&self, call: u32) -> bool {
        self.file
            .bindings
            .body(call)
            .is_some_and(|body| body.node == self.scope.home)
    }

    fn one(&self, call: u32, act: Act, is_saved: bool, effects: &HashMap<u32, Effect>) -> Followings {
        let mut follower = Follower::new(self.file, self.scope.home, call);
        follower.follow(call, Value::Result);
        let found = follower.found;
        let walker = |has_failed: bool, goes_on: bool| Walker {
            file: self.file,
            scope: self.scope,
            effects,
            choices: &found.choices,
            has_failed,
            gives_result: self.gives_result,
            known: Known::on_the_way(self.file, self.scope, call, goes_on),
        };
        let failures = found.choices.values().flat_map(|choice| choice.failed.iter().flatten());
        let first = walker(true, false);
        let goes_on = failures.into_iter().all(|branch| !first.run(*branch, true).stops);
        let walker = |has_failed: bool| walker(has_failed, goes_on);
        let mut failed = walker(true).from(call);
        failed
            .unless
            .extend(found.handlers.iter().map(|handler| Doubt::Call(*handler)));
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
            if failed.gives_error {
                Fate::Passed
            } else {
                Fate::Stopped
            }
        } else if self.is_asked(call, &found, &walker(true)) || self.is_answered(&found, failed.commit) {
            Fate::Told
        } else {
            Fate::Dropped
        };
        Followings {
            call,
            act,
            found,
            fate,
            failed,
            worked,
            is_saved,
        }
    }

    fn is_answered(&self, found: &Followed, commit: Option<u32>) -> bool {
        let Some(commit) = commit else { return false };
        let end = self.file.view.nodes[commit as usize].end;
        found.choices.iter().any(|(node, choice)| {
            let mut branches = choice.failed.iter().chain(&choice.worked).flatten();
            branches.any(|branch| self.file.start(*branch) > end) && answers(self.file, *node, choice)
        })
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
        let arms = view
            .field(node, "body")
            .map(|body| view.children(body))
            .unwrap_or_default();
        let sides = ["consequence", "alternative"]
            .into_iter()
            .filter_map(|side| view.field(node, side));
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
        let name = |call: &u32| callee(view, *call).unwrap_or_default().to_string();
        Reach {
            commit,
            returns: flow.returns,
            unless: flow.unless.iter().map(|one| one.named(&name)).collect(),
        }
    }

    fn loops_around(&self, call: u32) -> Vec<u32> {
        let view = &self.file.view;
        let outer = std::iter::successors(view.parent(call), |node| view.parent(*node));
        let inside = outer.take_while(|node| *node != self.scope.end);
        inside.filter(|node| LOOPS.contains(&view.kind(*node))).collect()
    }

    fn finished(&self, read: &[Followings], at: usize, onward: &Onward) -> Statement {
        let view = &self.file.view;
        let one = &read[at];
        let end = |node: u32| view.nodes[node as usize].end;
        let is_ruled_out = |sides: Vec<Option<u32>>, against: Vec<Option<u32>>, node: u32| {
            let holds = |sides: Vec<Option<u32>>| sides.iter().flatten().any(|side| self.file.covers(*side, node));
            holds(sides) && !holds(against)
        };
        let is_after_failure_of = |other: &Followings| {
            let mut choices = other.found.choices.values();
            choices.any(|choice| is_ruled_out(choice.failed.clone(), choice.worked.clone(), one.call))
        };
        let worked_first = |other: &Followings| {
            let choices = &other.found.choices;
            let taken = |node: u32| {
                choices
                    .get(&node)
                    .map(|choice| choice.worked.clone())
                    .unwrap_or_default()
            };
            !is_after_failure_of(other) && onward.comes_to(other.call, one.call, taken)
        };
        let failed_first = |other: &Followings| {
            let choices = &one.found.choices;
            let is_after_success = choices
                .values()
                .any(|choice| is_ruled_out(choice.worked.clone(), choice.failed.clone(), other.call));
            let taken = |node: u32| {
                choices
                    .get(&node)
                    .map(|choice| choice.failed.clone())
                    .unwrap_or_default()
            };
            other.fate == Fate::Dropped && !is_after_success && onward.comes_to(one.call, other.call, taken)
        };
        let is_lost = |other: &Followings| {
            let is_before = end(other.call) < self.file.start(one.call);
            let is_after = end(one.call) < self.file.start(other.call);
            is_before && worked_first(other) || is_after && failed_first(other)
        };
        let indices = || (0..read.len()).filter(|other| *other != at);
        let others = indices().filter(|other| is_lost(&read[*other])).collect();
        let loops = self.loops_around(one.call);
        let in_a_loop = |other: &usize| {
            let is_around = loops.iter().any(|around| self.file.covers(*around, read[*other].call));
            is_around && worked_first(&read[*other])
        };
        Statement {
            place: place(view, one.call),
            act: one.act.clone(),
            fate: one.fate,
            is_saved: one.is_saved,
            ignored: !one.found.is_used && !one.found.is_passed && !one.found.is_unclear,
            failed: self.reach(&one.failed),
            worked: self.reach(&one.worked),
            others,
            after_failure_of: indices().filter(|other| is_after_failure_of(&read[*other])).collect(),
            passes: (0..read.len()).filter(in_a_loop).collect(),
        }
    }
}
