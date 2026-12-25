use super::super::facts::Doubt;
use super::super::follow::{asks_about_the_database, tells};
use super::super::scope::Kind;
use super::{Effect, Flow, Walker};
use crate::rust::rules::support::{LOOPS, View, callee};

pub use crate::rust::rules::loops::passes::leaving::{EXITS, STOPS};

impl Walker<'_, '_> {
    pub fn run(&self, node: u32, in_handler: bool) -> Flow {
        let view = &self.file.view;
        match view.kind(node) {
            "closure_expression" | "async_block" | "function_item" | "const_block" => Flow::default(),
            "return_expression" => self.returned(node, in_handler),
            "break_expression" | "continue_expression" => Flow {
                stops: true,
                jump: target(view, node),
                ..Flow::default()
            },
            "if_expression" => {
                let condition = view
                    .field(node, "condition")
                    .map(|inner| self.run(inner, in_handler))
                    .unwrap_or_default();
                if condition.is_final() {
                    condition
                } else {
                    condition.then(self.branches(node, in_handler))
                }
            }
            "match_expression" => {
                let value = view
                    .field(node, "value")
                    .map(|inner| self.run(inner, in_handler))
                    .unwrap_or_default();
                if value.is_final() {
                    value
                } else {
                    value.then(self.branches(node, in_handler))
                }
            }
            kind if LOOPS.contains(&kind) => self.repeated(node, in_handler),
            "binary_expression" if matches!(view.marks(node), "&&" | "||") => self.halves(node, in_handler),
            "let_declaration" => self.held(node, in_handler),
            "macro_invocation" => {
                let inner = self.in_order(view.children(node), in_handler);
                let name = view.field(node, "macro").map_or("", |name| view.text(name));
                let last = name.rsplit("::").next().unwrap_or(name);
                self.ended(inner, STOPS.contains(&last), last == "bail")
            }
            "call_expression" => self.called(node, in_handler),
            _ => self.in_order(view.children(node), in_handler),
        }
    }

    fn ended(&self, inner: Flow, stops: bool, gives_error: bool) -> Flow {
        if inner.is_final() || !stops {
            inner
        } else {
            inner.then(Flow {
                stops,
                gives_error,
                ..Flow::default()
            })
        }
    }

    pub fn in_order(&self, nodes: &[u32], in_handler: bool) -> Flow {
        let mut flow = Flow::default();
        for node in nodes {
            flow = flow.then(self.run(*node, in_handler));
            if flow.is_final() {
                break;
            }
        }
        flow
    }

    fn called(&self, node: u32, in_handler: bool) -> Flow {
        let view = &self.file.view;
        let inner = self.in_order(view.children(node), in_handler);
        if inner.is_final() {
            return inner;
        }
        let effect = match self.effects.get(&node) {
            Some(Effect::Stops) => Flow {
                stops: true,
                ..Flow::default()
            },
            Some(Effect::StopsWith(at)) => Flow {
                unless: vec![Doubt::Statement(*at)],
                ..Flow::default()
            },
            Some(Effect::Commits) => Flow {
                commit: Some(node),
                stops: true,
                ..Flow::default()
            },
            None => {
                let ends = callee(view, node).is_some_and(|name| EXITS.contains(&name));
                let unless = if in_handler && !ends {
                    vec![Doubt::Call(node)]
                } else {
                    Vec::new()
                };
                Flow {
                    stops: ends,
                    unless,
                    ..Flow::default()
                }
            }
        };
        inner.then(effect)
    }

    pub fn leaving(&self, value: Option<u32>) -> Flow {
        let view = &self.file.view;
        let text = value.map_or("Ok(())", |value| view.text(value));
        let is_good = !self.gives_result || text.starts_with("Ok");
        let tells = value.is_some_and(|value| tells(self.file, value));
        match self.scope.kind {
            Kind::Named => Flow {
                stops: true,
                gives_error: !is_good,
                ..Flow::default()
            },
            Kind::Closure { begin } if text.starts_with("Ok") => Flow {
                stops: true,
                commit: Some(begin),
                ..Flow::default()
            },
            Kind::Parameter if is_good => Flow {
                stops: true,
                returns: true,
                tells,
                ..Flow::default()
            },
            _ => Flow {
                stops: true,
                gives_error: true,
                ..Flow::default()
            },
        }
    }

    fn returned(&self, node: u32, in_handler: bool) -> Flow {
        let value = self.file.view.children(node).first().copied();
        let inner = value.map(|value| self.run(value, in_handler)).unwrap_or_default();
        if inner.is_final() {
            inner
        } else {
            inner.then(self.leaving(value))
        }
    }

    pub fn body_of(&self, node: u32, in_handler: bool) -> Flow {
        let body = self.file.view.field(node, "body");
        let mut flow = body.map(|body| self.run(body, in_handler)).unwrap_or_default();
        if flow.jump == Some(node) {
            flow.jump = None;
            flow.stops = false;
        }
        flow
    }

    fn repeated(&self, node: u32, in_handler: bool) -> Flow {
        let view = &self.file.view;
        let head = view.field(node, "value").or_else(|| view.field(node, "condition"));
        let head = head.map(|head| self.run(head, in_handler)).unwrap_or_default();
        if head.is_final() {
            head
        } else {
            head.then(self.body_of(node, in_handler))
        }
    }

    fn halves(&self, node: u32, in_handler: bool) -> Flow {
        let view = &self.file.view;
        let side = |name: &str| {
            view.field(node, name)
                .map(|side| self.run(side, in_handler))
                .unwrap_or_default()
        };
        let left = side("left");
        if left.is_final() {
            return left;
        }
        let right = side("right");
        if right.commit.is_some() {
            left.then(Flow { stops: false, ..right })
        } else {
            left
        }
    }

    fn held(&self, node: u32, in_handler: bool) -> Flow {
        let value = self
            .file
            .view
            .field(node, "value")
            .map(|value| self.run(value, in_handler))
            .unwrap_or_default();
        if value.is_final() {
            value
        } else {
            value.then(self.branches(node, in_handler))
        }
    }

    pub fn branches(&self, node: u32, in_handler: bool) -> Flow {
        let view = &self.file.view;
        if let Some(choice) = self.choices.get(&node) {
            let branches = if self.has_failed {
                &choice.failed
            } else {
                &choice.worked
            };
            let flow = self.joined(node, branches, self.has_failed, choice.is_one_enough);
            let must_leave = self.has_failed && view.kind(node) == "let_declaration" && !flow.is_final();
            return Flow {
                stops: flow.stops || must_leave,
                ..flow
            };
        }
        match view.kind(node) {
            "if_expression" if view.field(node, "condition").is_some_and(|head| self.known.holds(head)) => view
                .field(node, "consequence")
                .map(|taken| self.run(taken, in_handler))
                .unwrap_or_default(),
            "if_expression" => {
                let sides = [view.field(node, "consequence"), view.field(node, "alternative")];
                self.joined(node, &sides, in_handler, false)
            }
            "match_expression" => {
                let arms = view
                    .field(node, "body")
                    .map(|body| view.children(body))
                    .unwrap_or_default();
                let arms = arms.iter().filter(|arm| view.kind(**arm) == "match_arm");
                let values: Vec<Option<u32>> = arms.map(|arm| view.field(*arm, "value")).collect();
                self.joined(node, &values, in_handler, false)
            }
            _ => Flow::default(),
        }
    }

    fn is_about_the_database(&self, node: u32) -> bool {
        let view = &self.file.view;
        let condition = view
            .field(node, "condition")
            .map(|condition| view.text(condition).to_string());
        let patterns = || {
            let arms = view
                .field(node, "body")
                .map(|body| view.children(body))
                .unwrap_or_default();
            let patterns = arms
                .iter()
                .filter_map(|arm| view.field(*arm, "pattern"))
                .map(|pattern| view.text(pattern));
            patterns.collect::<Vec<&str>>().join(" ")
        };
        asks_about_the_database(&condition.unwrap_or_else(patterns))
    }

    fn joined(&self, node: u32, branches: &[Option<u32>], in_handler: bool, is_one_enough: bool) -> Flow {
        let run = |branch: &Option<u32>| branch.map(|branch| self.run(branch, in_handler)).unwrap_or_default();
        let flows: Vec<Flow> = branches.iter().map(run).collect();
        let is_known = self.choices.contains_key(&node);
        let leaves_sometimes = flows.iter().any(Flow::leaves);
        let gives_error = flows.iter().any(|flow| flow.gives_error);
        let is_let_go = in_handler && !is_known && !self.is_about_the_database(node);
        if flows.is_empty() || leaves_sometimes && (is_one_enough || is_let_go) {
            return Flow {
                stops: leaves_sometimes,
                gives_error,
                ..Flow::default()
            };
        }
        if is_one_enough || is_let_go {
            let unless = flows.iter().flat_map(|flow| flow.unless.clone()).collect();
            return self.closed(&flows, unless);
        }
        self.either(&flows)
    }

    pub fn either(&self, flows: &[Flow]) -> Flow {
        let open: Vec<&Flow> = flows.iter().filter(|flow| !flow.leaves()).collect();
        let is_sure = !open.is_empty() && open.iter().all(|flow| !flow.unless.is_empty());
        let unless = match open.as_slice() {
            [only] => only.unless.clone(),
            _ if is_sure => vec![Doubt::Each(open.iter().map(|flow| flow.unless.clone()).collect())],
            _ => Vec::new(),
        };
        self.closed(flows, unless)
    }

    fn closed(&self, flows: &[Flow], unless: Vec<Doubt<u32>>) -> Flow {
        let stops = flows.iter().all(|flow| flow.stops);
        let reached = |flow: &&Flow| flow.commit.is_some() || flow.returns;
        let ways: Vec<&Flow> = flows.iter().filter(reached).collect();
        if let Some(first) = ways.iter().min_by_key(|flow| flow.waits_for_a_statement()) {
            let unless = match ways.as_slice() {
                [_, _, ..] if ways.iter().all(|flow| !flow.unless.is_empty()) => {
                    vec![Doubt::Each(ways.iter().map(|flow| flow.unless.clone()).collect())]
                }
                _ => first.unless.clone(),
            };
            return Flow {
                stops,
                unless,
                ..(*first).clone()
            };
        }
        let gives_error = flows.iter().any(|flow| flow.gives_error);
        let jumping = flows
            .iter()
            .filter(|flow| flow.jump.is_some())
            .min_by_key(|flow| flow.waits_for_a_statement());
        let before_the_jump = jumping.map(|flow| flow.unless.clone()).unwrap_or_default();
        Flow {
            stops,
            gives_error,
            jump: jumping.and_then(|flow| flow.jump),
            before_the_jump,
            unless,
            ..Flow::default()
        }
    }
}

pub fn target(view: &View, node: u32) -> Option<u32> {
    let label = |holder: u32| {
        let label = view.children(holder).iter().find(|child| view.kind(**child) == "label");
        label.map(|label| view.text(*label).trim_end_matches(':').trim())
    };
    let wanted = label(node);
    let mut at = view.parent(node);
    while let Some(outer) = at {
        if LOOPS.contains(&view.kind(outer)) && (wanted.is_none() || label(outer) == wanted) {
            return Some(outer);
        }
        at = view.parent(outer);
    }
    None
}
