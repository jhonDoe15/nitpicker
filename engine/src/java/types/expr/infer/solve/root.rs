//! Where inference starts: the outermost generic call an expression's type depends on, with the type its place asks
//! for.
use super::bounds::{inference, proper};
use super::poly::{Inside, Problem};
use super::resolve::named;
use crate::engine::source::{ancestor, parent, walk};
use crate::java::fields::Fields;
use crate::java::types::expr::{Call, call_arguments, unwrap};
use crate::java::types::model::Type;
use crate::java::types::scope::{Resolver, type_parameter};
use tree_sitter::Node;

impl<'a> Resolver<'a> {
    pub(in crate::java::types::expr) fn solved_call(&self, call: Node) -> Option<Type> {
        if !self.as_declared || self.generic_call(call).is_none() {
            return None;
        }
        if !self.solved.borrow().calls.contains_key(&call.id()) {
            self.solve_around(call);
        }
        self.solved.borrow().calls.get(&call.id()).cloned()
    }

    /// Whether the type of a generic call or diamond comes from solving it as javac does.
    pub fn solved(&self, value: Node) -> bool {
        self.solved_call(value).is_some()
    }

    pub(in crate::java::types::expr) fn solved_parameter(&self, lambda: Node, position: usize) -> Option<Type> {
        if !self.as_declared {
            return None;
        }
        if !self.solved.borrow().lambdas.contains_key(&lambda.id()) {
            self.solve_around(lambda);
        }
        self.solved.borrow().lambdas.get(&lambda.id())?.get(position).cloned()
    }

    /// A resolver that takes the parameters of one more lambda as given. Its other answers are its own.
    pub(super) fn assuming(&self, lambda: usize, taken: Vec<Type>) -> Resolver<'a> {
        let mut inner = self.linting();
        inner.solved = self.solved.clone();
        inner.resolving.borrow_mut().clone_from(&self.resolving.borrow());
        inner.busy.borrow_mut().clone_from(&self.busy.borrow());
        inner.solved.borrow_mut().lambdas.insert(lambda, taken);
        inner
    }

    /// Solves what the type of a generic call or the parameters of a lambda at `node` depend on.
    fn solve_around(&self, node: Node) {
        let root = self.root_of(node);
        if self.picking_around(root) {
            // The call the root is an argument of is being picked: its parameter is not known yet.
            self.skipped.set(self.skipped.get() + 1);
            return;
        }
        if !self.solved.borrow_mut().roots.insert(root.id()) {
            return;
        }
        let skipped = self.skipped.get();
        let mut problem = Problem::default();
        let inside: Inside = None;
        match self.root_call(root) {
            Some(call) => {
                let made = self.invoke(&mut problem, &inside, root, &call);
                let wanted = self.wanted(root);
                if let (Some(made), Some(wanted)) = (made, wanted)
                    && !matches!(wanted, Type::Primitive(_))
                {
                    self.below(&mut problem.bounds, &made, &wanted);
                }
            }
            None => match self.wanted(root) {
                Some(wanted) => self.constrain(&mut problem, &inside, root, &wanted),
                None => problem.bounds.unsure = true,
            },
        }
        self.reduce_deferred(&mut problem);
        let mut every = Vec::new();
        problem.calls.iter().for_each(|(_, made)| named(made, &mut every));
        self.resolve_variables(&mut problem.bounds, &every);
        self.keep(root, problem, self.skipped.get() != skipped);
    }

    /// Stores what was solved. Everything answered inside the root while it was being solved is dropped.
    fn keep(&self, root: Node, problem: Problem, refused: bool) {
        let mut solved = self.solved.borrow_mut();
        // A variable of a method that was not filled in is no type a place here can have.
        let foreign = |kind: &Type| {
            problem.bounds.applied(kind).contains(&|part| {
                matches!(part, Type::Variable(name)
                    if inference(part).is_none() && type_parameter(self.file, root, name).is_none())
            })
        };
        let converted = problem.bounds.variables.iter().any(|variable| {
            let found = variable.found.as_ref();
            variable
                .vague
                .as_ref()
                .zip(found)
                .is_some_and(|(bound, found)| self.may_be_raw(root, found, bound))
        });
        let unsure = converted
            || problem.bounds.unsure
            || problem.calls.iter().any(|(_, made)| foreign(made))
            || problem.lambdas.iter().any(|(_, taken)| taken.iter().any(foreign));
        walk(root, |node| {
            let id = node.id();
            self.cache.borrow_mut().remove(&id);
            self.loose.borrow_mut().remove(&id);
            if unsure {
                solved.calls.remove(&id);
                solved.lambdas.remove(&id);
                if id != root.id() {
                    solved.roots.remove(&id);
                }
            }
        });
        if unsure {
            // A guard can let the same question through later.
            if refused {
                solved.roots.remove(&root.id());
            }
            return;
        }
        for (id, made) in problem.calls {
            let made = problem.bounds.applied(&made);
            if proper(&made) {
                solved.calls.insert(id, made);
            }
        }
        solved.lambdas.extend(problem.lambdas);
    }

    /// Whether a type may meet the generic bound `bound` only as a raw type: javac then converts the argument
    /// unchecked and erases the result of the call.
    fn may_be_raw(&self, at: Node, found: &Type, bound: &str) -> bool {
        match found {
            Type::Variable(name) => {
                type_parameter(self.file, at, name).is_none_or(|declared| !self.written_generic(declared, bound))
            }
            Type::Class(..) => {
                self.raw(found)
                    || self.index.seen_raw(found, bound)
                    || self
                        .index
                        .declared_arguments_as(found, bound)
                        .is_none_or(|arguments| arguments.is_empty())
            }
            _ => true,
        }
    }

    /// Whether a type parameter is declared with `bound` and its type arguments, as `E extends Enum<E>`.
    fn written_generic(&self, parameter: Node, bound: &str) -> bool {
        let simple = bound.rsplit('.').next().unwrap_or(bound);
        let mut written = false;
        walk(parameter, |node| {
            written |= node.kind() == "generic_type"
                && node.parent().is_some_and(|holder| holder.kind() == "type_bound")
                && node.named_child(0).is_some_and(|name| {
                    let name = self.file.text_of(name);
                    name.rsplit('.').next() == Some(simple)
                });
        });
        written
    }

    /// The call a root is, when it has variables to solve: its result depends on them, or a lambda it takes does.
    fn root_call(&self, root: Node) -> Option<Call> {
        self.generic_call(root).or_else(|| {
            let takes = root.kind() == "method_invocation"
                && root.field("type_arguments").is_none()
                && call_arguments(root)
                    .into_iter()
                    .any(|argument| matches!(unwrap(argument).kind(), "lambda_expression" | "method_reference"));
            takes
                .then(|| self.resolve_call(root))
                .flatten()
                .filter(|call| !call.raw && !call.method.type_parameters.is_empty())
        })
    }

    /// Whether the call the root is an argument of is being picked right now.
    fn picking_around(&self, root: Node) -> bool {
        let mut at = root;
        while let Some(holder) = parent(at) {
            match holder.kind() {
                "parenthesized_expression" | "ternary_expression" => at = holder,
                "argument_list" => {
                    return parent(holder).is_some_and(|call| self.resolving.borrow().contains_key(&call.id()));
                }
                _ => return false,
            }
        }
        false
    }

    /// The type a place asks of the outermost expression.
    fn wanted(&self, root: Node) -> Option<Type> {
        self.target(root, true).filter(proper)
    }

    /// Climbs while the place of an expression is itself being inferred.
    fn root_of<'t>(&self, node: Node<'t>) -> Node<'t> {
        let mut at = node;
        loop {
            let Some(holder) = parent(at) else { return at };
            let above = match holder.kind() {
                "parenthesized_expression" => Some(holder),
                "ternary_expression" if holder.field("condition") != Some(at) => Some(holder),
                "argument_list" => parent(holder).filter(|call| {
                    let call = unwrap(*call);
                    self.generic_call(call).is_some() || self.takes_function(call, at)
                }),
                "lambda_expression" if holder.field("body") == Some(at) => Some(holder),
                "yield_statement" => ancestor(holder, &["switch_expression"]),
                "expression_statement" => parent(holder)
                    .filter(|rule| rule.kind() == "switch_rule")
                    .and_then(|_| ancestor(holder, &["switch_expression"])),
                "return_statement" => ancestor(holder, &["lambda_expression", "method_declaration", "class_body"])
                    .filter(|scope| scope.kind() == "lambda_expression"),
                _ => None,
            };
            match above {
                Some(above) => at = above,
                None => return at,
            }
        }
    }

    /// Whether an argument is a lambda or method reference of a generic method.
    fn takes_function(&self, call: Node, argument: Node) -> bool {
        matches!(unwrap(argument).kind(), "lambda_expression" | "method_reference")
            && self
                .resolve_any(call)
                .is_some_and(|call| !call.method.type_parameters.is_empty())
    }
}
