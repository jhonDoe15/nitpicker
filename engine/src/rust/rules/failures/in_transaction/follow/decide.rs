use super::arms::arms;
use super::choices::{of_condition, of_let, of_match};
use super::climb::Step;
use super::{Follower, Value};

impl Follower<'_, '_> {
    pub(super) fn compared(&mut self, outer: u32, value: Value) -> Step {
        let marks = self.file.view.marks(outer);
        match value {
            Value::Result => self.lose(value),
            Value::Truth { .. } if matches!(marks, "&&" | "||") => self.joined(outer, value),
            Value::Flag => Step::On(outer, value),
            _ => Step::On(outer, Value::Default),
        }
    }

    fn joined(&mut self, outer: u32, value: Value) -> Step {
        let view = &self.file.view;
        let mut top = outer;
        while let Some(next) = view
            .parent(top)
            .filter(|next| matches!(view.kind(*next), "binary_expression" | "parenthesized_expression"))
        {
            top = next;
        }
        let choice = view.parent(top).filter(|choice| view.kind(*choice) == "if_expression");
        let marks = view.marks(outer);
        let is_sure = matches!(
            (marks, value),
            ("&&", Value::Truth { good: true }) | ("||", Value::Truth { good: false })
        );
        let is_plain = top == outer;
        match choice {
            Some(choice) => self.decide(choice, value, !(is_sure && is_plain)),
            None if is_sure => Step::On(outer, value),
            None => Step::On(outer, Value::Default),
        }
    }

    pub(super) fn decide(&mut self, choice: u32, value: Value, is_one_enough: bool) -> Step {
        self.found.is_used = true;
        let is_loop = self.file.view.kind(choice) == "while_expression";
        match value {
            Value::Result => return self.lose(value),
            Value::Truth { good } if !is_loop => {
                let found = of_condition(self.file, choice, good, is_one_enough);
                self.found.choices.insert(choice, found);
            }
            _ => self.found.asked.push(choice),
        }
        Step::End
    }

    pub(super) fn condition(&mut self, node: u32, value: Value, is_chain: bool) -> Step {
        self.found.is_used = true;
        let view = &self.file.view;
        let mut outer = view.parent(node);
        let mut in_chain = is_chain;
        while let Some(chain) = outer.filter(|outer| view.kind(*outer) == "let_chain") {
            in_chain = true;
            outer = view.parent(chain);
        }
        let Some(choice) = outer.filter(|outer| view.kind(*outer) == "if_expression") else {
            return self.lose(value);
        };
        if is_chain {
            return self.decide(choice, value, true);
        }
        if matches!(value, Value::Default | Value::Flag | Value::Handed) {
            self.found.asked.push(choice);
            return Step::End;
        }
        match of_let(self.file, choice, node, value, in_chain) {
            Some(found) => {
                self.found.choices.insert(choice, found);
                self.handed_on(choice)
            }
            None => self.lose(value),
        }
    }

    pub(super) fn choose(&mut self, matched: u32, value: Value) -> Step {
        if matches!(value, Value::Default | Value::Flag | Value::Handed) {
            self.found.asked.push(matched);
            return Step::End;
        }
        for name in arms(self.file, matched, value).into_iter().filter_map(|arm| arm.name) {
            self.read_again(name, value);
        }
        let found = of_match(self.file, matched, value);
        if found.failed.is_empty() {
            return self.pass();
        }
        self.found.choices.insert(matched, found);
        self.handed_on(matched)
    }

    fn handed_on(&mut self, choice: u32) -> Step {
        let failed = self.found.choices[&choice].failed.clone();
        for value in super::told::values_of(self.file, &failed) {
            if self
                .seen
                .insert((choice, matches!(value, Value::Result | Value::Handed)))
            {
                self.follow(choice, value);
            }
        }
        Step::End
    }
}
