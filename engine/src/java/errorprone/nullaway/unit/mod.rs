//! Checks each body of a file in turn: methods, initializers, lambdas and enum constants.
use super::super::Context;
use super::flow::store::{Store, write};
use super::{Flow, NONNULL, NULLABLE, Seen, fields, functional, lookup, sites, streams};
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::walk;
use crate::java::flow::cfg;
use bodies::{surroundings, unit, unmarked};
use std::collections::HashMap;
use tree_sitter::Node;

pub mod bodies;
mod dereferences;
mod parameters;

/// What the bodies of a file found out so far, for the bodies inside and after them.
struct Bodies<'a, 't> {
    context: &'a Context<'a>,
    /// What is known where a lambda or a class inside a method starts, by node.
    inner: HashMap<usize, Vec<(String, u8)>>,
    reported: Seen,
    /// The paths a stream's earlier steps keep only when they are not null, by the lambda that takes them.
    streamed: HashMap<usize, Vec<String>>,
    summary: fields::Summary<'t>,
}

pub fn null_away(context: &Context, root: Node) {
    if root.tag() != "program" {
        return;
    }
    let mut bodies = Bodies {
        context,
        inner: HashMap::new(),
        reported: Seen::new(),
        streamed: HashMap::new(),
        summary: fields::Summary::default(),
    };
    walk(root, |node| bodies.visit(node));
    fields::check(context, root, &bodies.summary);
}

impl<'a, 't> Bodies<'a, 't> {
    fn visit(&mut self, node: Node<'t>) {
        let is_method = node.tag() == "method_declaration";
        let stands_in = matches!(node.tag(), "lambda_expression" | "method_reference");
        let unit = unit(node);
        if !(is_method || stands_in || unit.is_some()) || unmarked(self.context, node) {
            return;
        }
        if is_method {
            sites::overriding(self.context, node);
        }
        if stands_in {
            functional::standing_in(self.context, node);
        }
        if let Some((body, parameters)) = unit {
            self.check(node, body, parameters);
        }
    }

    fn check(&mut self, node: Node<'t>, body: Node<'t>, parameters: Option<Node<'t>>) {
        let mut flow = self.flow(body);
        let start = self.start(&mut flow, node, parameters);
        let inputs = flow.run(start);
        self.pass_on(&mut flow, &inputs, node);
        let wanted = fields::wanted(self.context, node);
        if wanted.0 || wanted.1 {
            flow.observe(&inputs, node, wanted, &mut self.summary);
        }
        flow.report_steps(node, &mut self.reported);
        flow.report_tests(&mut self.reported);
        flow.copy = 0;
        match node.kind() {
            "variable_declarator" => flow.initialized(node),
            "lambda_expression" => flow.lambda_value(node),
            "enum_constant" => flow.sites(node, node, &mut self.reported),
            _ => {}
        }
        self.inner.extend(flow.inner);
    }

    fn flow(&self, body: Node<'t>) -> Flow<'a, 't> {
        let context = self.context;
        let cfg = cfg::build(context.file, body, &|call| lookup::guard(context, call));
        let owners = cfg
            .results
            .iter()
            .flat_map(|(switch, results)| results.iter().map(|result| (result.id(), *switch)))
            .collect();
        Flow {
            context,
            cfg,
            paths: HashMap::new(),
            values: HashMap::new(),
            copy: 0,
            locals: Default::default(),
            inner: HashMap::new(),
            owners,
        }
    }

    /// What is known where a body starts: from the code around it, its parameters and the stream it is a step of.
    fn start(&self, flow: &mut Flow<'a, 't>, node: Node<'t>, parameters: Option<Node<'t>>) -> Store {
        let mut start = Store::new();
        let around = surroundings(node).and_then(|key| self.inner.get(&key));
        for (name, value) in around.into_iter().flatten() {
            if !name.contains('.') {
                flow.locals.insert(name.clone());
            }
            let path = flow.path(name.clone());
            write(&mut start, path, *value);
        }
        flow.start_parameters(node, parameters, &mut start);
        for name in self.streamed.get(&node.id()).into_iter().flatten() {
            let path = flow.path(name.clone());
            write(&mut start, path, NONNULL);
        }
        start
    }

    /// Hands what a stream step's lambda lets through to the lambda of the next step.
    fn pass_on(&mut self, flow: &mut Flow<'a, 't>, inputs: &[Option<Store>], node: Node<'t>) {
        if node.kind() != "lambda_expression" {
            return;
        }
        let Some(taker) = streams::taker(self.context, node) else {
            return;
        };
        if let Some(to) = streams::parameter_names(self.context, taker).into_iter().next() {
            self.streamed.insert(taker.id(), flow.passed(inputs, node, to));
        }
    }
}
