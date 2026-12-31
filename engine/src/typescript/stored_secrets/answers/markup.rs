//! A server component hands what it loads to a client component, which the browser receives.
use crate::typescript::stored_secrets::eval::{Frame, Machine};
use crate::typescript::stored_secrets::value::{Closure, Value};
use crate::typescript::syntax::Element;

impl Machine<'_> {
    fn runs_in_browser(&self, module: usize) -> bool {
        self.project.sources[module]
            .directives
            .iter()
            .any(|one| one == "use client")
    }

    pub fn markup(&mut self, frame: &mut Frame, element: &Element) -> Value {
        let component = element.tag.as_ref().filter(|tag| tag.starts_with(char::is_uppercase));
        let found = component.map(|tag| self.lookup(frame, tag));
        match found {
            Some(Value::Function(closure)) if !self.runs_in_browser(frame.module) => {
                self.component(frame, &closure, element);
            }
            _ => {
                for (_, node) in &element.attributes {
                    self.eval(frame, node);
                }
            }
        }
        for child in &element.children {
            self.eval(frame, child);
        }
        Value::Unknown
    }

    /// A component of the server is run; one of the browser is sent its attributes.
    fn component(&mut self, frame: &mut Frame, closure: &Closure, element: &Element) {
        if self.runs_in_browser(closure.module) {
            for (_, node) in &element.attributes {
                self.answer(frame, node);
            }
        } else {
            self.rendered(frame, closure, element);
        }
    }

    fn rendered(&mut self, frame: &mut Frame, closure: &Closure, element: &Element) {
        let mut names = Vec::new();
        let mut values = Vec::new();
        for (name, node) in &element.attributes {
            let value = self.eval(frame, node);
            names.push((name.clone().unwrap_or_default(), value.clone()));
            values.push(value);
        }
        let props = self.heap.record(names);
        let before = self.found.all.len();
        self.invoke(closure, &[props], false);
        let nodes: Vec<_> = element.attributes.iter().map(|(_, node)| node.clone()).collect();
        self.relocate(frame, (&nodes, &values), before);
    }
}
