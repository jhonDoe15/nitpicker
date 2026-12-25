//! Calls that never come back normally. SpotBugs ends a path at a call to a method that always throws, so what
//! follows the call on that path is not reached: a dereference after `if (x == null) fail("...")` is not a dereference
//! of null when `fail` only throws. A method that only loops (no way out and no throw) does not end the path; one
//! with no way to return that may either loop or throw does. SpotBugs 4.9.8 does so for a method of the same class,
//! of another class of the run, inherited from a library class, and for a static method that only calls such a
//! static method (`relays`). A call that may run an override counts only when every override in a class of the run
//! below the receiver's type always throws too: one that returns keeps the path going, while one in a class beside
//! the receiver's type does not matter. A `super.` call runs only the method it names. No method of an abstract class or an interface counts (such a body is a default for subclasses to
//! replace).
//!
//! The null-pointer patterns build their flow graphs (`nulls::effects::Unit`) with `Context::guards`, so all of them
//! agree on where a path ends. Other detectors keep such calls as returning: on library stubs whose methods throw
//! until a framework rewrites them at load time, SpotBugs reports dead stores and redundant checks before them that
//! are noise. A method of a library is known by its class file (`Detail::halts`); one of the run by its body,
//! through `Elsewhere` when another file declares it. Only calls made as statements are asked about: a call whose
//! result is used is taken to return.
use super::Context;
use crate::engine::source::{children, parent};
use crate::java::flow::cfg::{self, Cfg, Exit, Guard};
use crate::java::types::expr::Call;
use crate::java::types::model::{Method, Type, flag};
use tree_sitter::Node;

/// How many methods may be worked out inside each other before the innermost is taken to return.
const DEEPEST: usize = 16;

pub type Key = (String, String, String);

pub fn key(call: &Call) -> Key {
    (
        call.declaring.clone(),
        call.method.name.clone(),
        format!("{:?}", call.method.parameters),
    )
}

/// The parameters of a member: those of the record for its compact constructor.
pub fn parameters<'a>(class: Node<'a>, member: Node<'a>) -> Option<Node<'a>> {
    match member.kind() {
        "compact_constructor_declaration" => class.child_by_field_name("parameters"),
        _ => member.child_by_field_name("parameters"),
    }
}

/// The declaration of a method or constructor in the body of a class of the file.
pub fn declaration<'a>(context: &Context<'a>, class: Node<'a>, method: &Method) -> Option<Node<'a>> {
    let body = class.child_by_field_name("body")?;
    let mut members = children(body);
    members.extend(
        children(body)
            .into_iter()
            .filter(|part| part.kind() == "enum_body_declarations")
            .flat_map(children),
    );
    members.into_iter().find(|member| {
        let named = match member.kind() {
            "method_declaration" => member
                .child_by_field_name("name")
                .is_some_and(|name| context.text(name) == method.name),
            "constructor_declaration" | "compact_constructor_declaration" => method.name == "<init>",
            _ => false,
        };
        named && context.resolver.parameters(parameters(class, *member)).0 == method.parameters
    })
}

/// Whether a method invocation is made on `super` (`super.m()` or `Outer.super.m()`): compiled to a call that runs
/// exactly the named method, never an override.
fn through_super(call: Node) -> bool {
    children(call).iter().any(|part| part.kind() == "super")
}

/// Whether no path through the graph leaves it normally (falls out of its end or reaches a `return`) and some path
/// throws: ends at a `throw` or at a call that never returns. An exception a block may throw reaches the handlers
/// around it. A graph whose every path loops forever does not count.
fn always_throws(graph: &Cfg) -> bool {
    let mut seen = vec![false; graph.blocks.len()];
    let mut todo = vec![0];
    let mut throws = false;
    while let Some(at) = todo.pop() {
        if seen.get(at).is_none_or(|known| *known) {
            continue;
        }
        seen[at] = true;
        let block = &graph.blocks[at];
        match &block.exit {
            Exit::End => {
                throws |= at != graph.end
                    && block
                        .steps
                        .last()
                        .is_some_and(|last| matches!(last.kind(), "throw_statement" | "method_invocation"))
            }
            Exit::Jump(to) => todo.push(*to),
            Exit::Branch(_, holds, fails) => todo.extend([*holds, *fails]),
            Exit::Any(targets) => todo.extend(targets),
        }
        todo.extend(block.catches.iter().flatten().map(|catch| catch.block));
    }
    let returns = seen.get(graph.end).is_some_and(|reached| *reached) || graph.returns.iter().any(|at| seen[*at]);
    throws && !returns
}

impl<'a> Context<'a> {
    /// What a call does after it returns, for the flow graphs of the detectors: nothing, or it never returns.
    pub fn guards(&self, call: Node) -> Vec<Guard> {
        if self.halts(call) {
            vec![Guard::Always]
        } else {
            Vec::new()
        }
    }

    /// Whether a call made as a statement never comes back normally: the method it names always throws, and so does
    /// every method of the run that the call may run in its place. A `super.` call (also `Outer.super.`) runs exactly
    /// the method it names, so no override is asked about.
    pub fn halts(&self, call: Node) -> bool {
        self.statement_call(call).is_some_and(|resolved| {
            self.named_halts(&resolved) && (through_super(call) || !self.overridden_by_returning(&resolved))
        })
    }

    /// Whether a call in the body of a method being worked out ends the path there. SpotBugs 4.9.8 follows a call
    /// only from a static method to a static method: an instance method whose body only calls one that always throws
    /// (through `this`, `super.`, a parameter, or a static method) is taken to return, and so is a static method whose
    /// body only calls an instance method that always throws.
    fn relays(&self, method: &Method, call: Node) -> bool {
        method.is_static
            && self
                .statement_call(call)
                .is_some_and(|resolved| resolved.method.is_static && self.named_halts(&resolved))
    }

    /// The method a call made as a statement names. A call whose result is used is taken to return.
    fn statement_call(&self, call: Node) -> Option<Call> {
        if call.kind() != "method_invocation"
            || !parent(call).is_some_and(|above| above.kind() == "expression_statement")
        {
            return None;
        }
        self.resolver.resolve_call(call)
    }

    /// Whether a class of the run below the receiver's type overrides the called method with one that may return.
    fn overridden_by_returning(&self, call: &Call) -> bool {
        let index = self.resolver.index;
        let sealed = call.method.flags & flag::FINAL != 0
            || index
                .get(&call.declaring)
                .is_some_and(|info| info.flags & flag::FINAL != 0);
        if call.method.is_static || call.method.is_private || call.method.name == "<init>" || sealed {
            return false;
        }
        let receiver = match &call.receiver {
            Type::Class(name, _) => name.split('&').next().unwrap_or(name).to_string(),
            _ => call.declaring.clone(),
        };
        let below = self.project.sources.keys().filter(|class| {
            **class != call.declaring && index.is_subtype(class, &receiver) && index.is_subtype(class, &call.declaring)
        });
        below.filter_map(|class| index.get(class)).any(|info| {
            let overriding = info.methods.iter().find(|method| {
                method.name == call.method.name
                    && method.parameters == call.method.parameters
                    && !method.is_static
                    && !method.is_abstract
            });
            overriding.is_some_and(|method| {
                let own = Call {
                    raw: false,
                    receiver: Type::Class(info.name.clone(), Vec::new()),
                    declaring: info.name.clone(),
                    method: method.clone(),
                };
                !self.named_halts(&own)
            })
        })
    }

    /// Whether the method a call names always throws, its overrides aside. This does not depend on the receiver, so
    /// it is what is kept per method, here and in `Elsewhere`.
    pub(crate) fn named_halts(&self, call: &Call) -> bool {
        let index = self.resolver.index;
        if call.method.is_abstract
            || index
                .get(&call.declaring)
                .is_none_or(|info| info.is_interface || info.flags & flag::ABSTRACT != 0)
        {
            return false;
        }
        if call.method.detail.halts {
            return true;
        }
        let Some(class) = self.classes.get(&call.declaring) else {
            return self.elsewhere.halts(self.project, call).unwrap_or(false);
        };
        let wanted = key(call);
        if let Some(known) = self.halting.borrow().get(&wanted) {
            return *known;
        }
        let body = declaration(self, *class, &call.method).and_then(|declared| declared.child_by_field_name("body"));
        let Some(body) =
            body.filter(|_| self.proving.borrow().len() < DEEPEST && !self.proving.borrow().contains(&wanted))
        else {
            return false;
        };
        self.proving.borrow_mut().push(wanted.clone());
        let found = always_throws(&cfg::build(self.file, body, &|node| {
            if self.relays(&call.method, node) {
                vec![Guard::Always]
            } else {
                Vec::new()
            }
        }));
        self.proving.borrow_mut().pop();
        self.halting.borrow_mut().insert(wanted, found);
        found
    }
}
