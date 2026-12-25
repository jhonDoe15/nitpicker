//! `no-child-wait-after-local-work`: waiting on a child process after in-process work it does not depend on. Ported
//! from `no-child-wait-after-local-work.mts`.
use super::child_steps::{ChildStarter, step_call};
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::catch_names::{declared_symbol, keep_references};
use crate::typescript::rules::runtime::processes::bindings::subprocess_bindings;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_assertions::unowned_async::nodes::ModuleBindings;
use oxc_semantic::SymbolId;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

const RULE: &str = "no-child-wait-after-local-work";
const MESSAGE: &str = "This waits for a child process after in-process work that the child does not read, and the two results are only combined later. The parent keeps the memory that work grew (V8 does not give the pages back) while the child runs, so the machine holds both peaks at once. Run the child step first and the in-process step after it; the result keeps its order.";

struct Step<'v> {
    statement: Node<'v>,
    id: Node<'v>,
    child: bool,
    plain: bool,
}

struct Scan<'s, 'a, 'v> {
    env: Env<'s, 'a, 'v>,
    bindings: &'s ModuleBindings,
    starter: &'s ChildStarter,
    type_reads: HashMap<SymbolId, Vec<Node<'v>>>,
    cache: RefCell<HashMap<u32, Rc<Vec<Node<'v>>>>>,
}

/// The names oxc leaves without a reference, which `references_with_types` adds as reads: the entity of
/// `import x = name` and the parameter name of a type predicate. Found in one pass over the file.
fn type_reads<'v>(env: Env<'_, '_, 'v>, nodes: impl Iterator<Item = Node<'v>>) -> HashMap<SymbolId, Vec<Node<'v>>> {
    let mut found: HashMap<SymbolId, Vec<Node<'v>>> = HashMap::new();
    for node in nodes {
        let named = if node.is("TSImportEqualsDeclaration") {
            let mut entity = node.node("moduleReference");
            while let Some(qualified) = entity.filter(|entity| entity.is("TSQualifiedName")) {
                entity = qualified.node("left");
            }
            entity
        } else if node.is("TSTypePredicate") {
            node.node("parameterName")
        } else {
            None
        };
        let Some(identifier) = named.filter(|named| named.is("Identifier")) else {
            continue;
        };
        let resolved = identifier
            .name()
            .and_then(|name| env.scopes.variable_by_name(&name, identifier.start()));
        if let Some(symbol) = resolved {
            found.entry(symbol).or_default().push(identifier);
        }
    }
    found
}

impl<'v> Scan<'_, '_, 'v> {
    fn step_of(&self, statement: Node<'v>) -> Option<Step<'v>> {
        let declarations = statement.nodes("declarations");
        let [declarator] = declarations.as_slice() else {
            return None;
        };
        if !statement.is("VariableDeclaration") {
            return None;
        }
        let call = step_call(declarator.node("init"))?;
        let id = declarator.node("id").filter(|id| id.is("Identifier"))?;
        let plain = call.node("callee").is_some_and(|callee| callee.is("Identifier"));
        Some(Step {
            statement,
            id,
            child: self.starter.starts_child(self.env, call, self.bindings),
            plain,
        })
    }

    fn references(&self, id: Node<'v>) -> Rc<Vec<Node<'v>>> {
        if let Some(found) = self.cache.borrow().get(&id.index) {
            return Rc::clone(found);
        }
        let symbol = declared_symbol(self.env.scopes, id);
        let direct = symbol
            .map(|symbol| keep_references(self.env.scopes, symbol, self.env.scopes.references(symbol)))
            .unwrap_or_default();
        let typed = symbol
            .and_then(|symbol| self.type_reads.get(&symbol))
            .into_iter()
            .flatten()
            .copied();
        let found: Vec<Node<'v>> = direct
            .into_iter()
            .map(|reference| reference.identifier)
            .chain(typed)
            .filter(|identifier| identifier.is("Identifier") && *identifier != id)
            .collect();
        let found = Rc::new(found);
        self.cache.borrow_mut().insert(id.index, Rc::clone(&found));
        found
    }

    fn read_in(&self, step: &Step<'v>, statement: Node<'v>) -> bool {
        self.references(step.id)
            .iter()
            .any(|identifier| statement.contains(*identifier))
    }

    fn combined(&self, local: &Step<'v>, child: &Step<'v>) -> bool {
        let child_reads = self.references(child.id);
        self.references(local.id).iter().any(|identifier| {
            identifier.ancestors().any(|ancestor| {
                ancestor.is("ArrayExpression")
                    && !child.statement.contains(ancestor)
                    && child_reads.iter().any(|read| ancestor.contains(*read))
            })
        })
    }

    fn check(&self, body: Node<'v>) -> Vec<Node<'v>> {
        let steps: Vec<Step<'v>> = body
            .nodes("body")
            .into_iter()
            .filter_map(|statement| self.step_of(statement))
            .collect();
        let waits = |index: usize, step: &Step<'v>| {
            step.child
                && steps[..index].iter().any(|local| {
                    !local.child && local.plain && !self.read_in(local, step.statement) && self.combined(local, step)
                })
        };
        steps
            .iter()
            .enumerate()
            .filter(|(index, step)| waits(*index, step))
            .map(|(_, step)| step.statement)
            .collect()
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let bindings = subprocess_bindings(view.program());
    let starter = ChildStarter::default();
    let cache = RefCell::new(HashMap::new());
    let scan = Scan {
        env,
        bindings: &bindings,
        starter: &starter,
        type_reads: type_reads(env, view.nodes()),
        cache,
    };
    let mut found = Vec::new();
    for function in view.nodes().filter(|node| {
        matches!(
            node.kind(),
            "FunctionDeclaration" | "FunctionExpression" | "ArrowFunctionExpression"
        )
    }) {
        if let Some(body) = function.node("body").filter(|body| body.is("BlockStatement")) {
            found.extend(
                scan.check(body)
                    .into_iter()
                    .map(|statement| (statement.start(), statement.end())),
            );
        }
    }
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}
