//! Where the values of a call come from: a static field of this module, or the caller.
use super::Access;
use crate::java::bytecode::class::{ACC_STATIC, Field};
use crate::java::bytecode::code::opcodes::{ACONST_NULL, ARETURN, GETFIELD, GETSTATIC, INVOKESTATIC, PUTSTATIC};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::index::{ACC_INTERFACE, ACC_PRIVATE};
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::{Origins, is_load};
use crate::java::effects::races::beans;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;

impl Access<'_> {
    /// The class whose static field or accessor a value comes out of, when every way to the value does: directly or
    /// through calls on what came out.
    pub(super) fn from_static(&self, flow: &Rc<MethodFlow>, value: Option<Sources<'_>>) -> Option<Arc<str>> {
        let mut holder = None;
        self.all_static(flow, value, &mut HashSet::new(), &mut holder).then_some(holder)?
    }

    fn all_static(
        &self,
        flow: &Rc<MethodFlow>,
        value: Option<Sources<'_>>,
        seen: &mut HashSet<usize>,
        holder: &mut Option<Arc<str>>,
    ) -> bool {
        Origins::new(flow).identity(value).terminals.items().iter().all(|at| {
            let at = *at as usize;
            if !seen.insert(at) || flow.is(at, ACONST_NULL) {
                return true;
            }
            if flow.is(at, GETSTATIC) {
                let Some(field) = flow.field(at).filter(|field| self.fixed_field(field)) else { return false };
                holder.get_or_insert_with(|| field.owner.clone());
                return true;
            }
            let Some(call) = flow.call(at).filter(|_| !self.handed(flow, at)) else { return false };
            if !flow.is(at, INVOKESTATIC) {
                let per_thread = self.program.index.is_subtype(&call.owner, "java/lang/ThreadLocal");
                return !per_thread && self.all_static(flow, flow.receiver(at), seen, holder);
            }
            let given = self.ours(&call.owner) && self.gives_static(call);
            if given {
                holder.get_or_insert_with(|| call.owner.clone());
            }
            given
        })
    }

    /// Whether a static method only returns what static fields of this module hold.
    fn gives_static(&self, call: &Member) -> bool {
        let Some(body) = self.body(call) else { return false };
        let origins = Origins::new(&body);
        let mut held = false;
        let all = (0..body.len()).filter(|at| body.is(*at, ARETURN)).all(|at| {
            origins.identity(body.top(at)).terminals.items().iter().all(|from| {
                let from = *from as usize;
                let field = body.is(from, GETSTATIC) && body.field(from).is_some_and(|field| self.fixed_field(field));
                held |= field;
                field || body.is(from, ACONST_NULL)
            })
        });
        all && held
    }

    /// Whether a field belongs to this module and no non-private method sets it from its parameter.
    fn fixed_field(&self, field: &Member) -> bool {
        if !self.ours(&field.owner) {
            return false;
        }
        let Some(node) = self.program.index.node(&field.owner) else { return false };
        !node.class.methods.iter().enumerate().any(|(at, method)| {
            if method.access & ACC_PRIVATE != 0 || &*method.name == "<clinit>" {
                return false;
            }
            let Some(body) = self.program.body(node, at) else { return false };
            let receiver = usize::from(method.access & ACC_STATIC == 0);
            (0..body.len()).any(|at| {
                let sets = body.is(at, PUTSTATIC)
                    && body.field(at).is_some_and(|set| set.name == field.name && set.owner == field.owner);
                let parameters = || Origins::new(&body).identity(body.top(at)).parameters;
                sets && parameters().items().iter().any(|slot| *slot as usize >= receiver)
            })
        })
    }

    /// Whether the call is given a collaborator that its caller was given or holds.
    pub(super) fn handed(&self, flow: &MethodFlow, at: usize) -> bool {
        let Some(call) = flow.call(at) else { return false };
        descriptor::arguments(&call.desc).iter().enumerate().any(|(position, kind)| {
            let client = kind.strip_prefix('L').and_then(|kind| kind.strip_suffix(';'));
            client.is_some_and(|client| self.collaborator(client))
                && Origins::new(flow).depends_on(flow.argument(at, position), |from| {
                    let parameter = is_load(flow, from) && flow.local(from).is_some_and(|stores| stores.is_empty());
                    parameter || self.is_own_read(flow, from)
                })
        })
    }

    /// A client, or a class of this module that stands for one: an interface, a component or a class holding a client.
    fn collaborator(&self, kind: &str) -> bool {
        if self.program.kinds.is_client(kind) {
            return true;
        }
        let Some(node) = self.program.index.node(kind) else { return false };
        let holds = |field: &Field| {
            let held = field.desc.strip_prefix('L').and_then(|held| held.strip_suffix(';'));
            field.access & ACC_STATIC == 0 && held.is_some_and(|held| self.program.kinds.is_client(held))
        };
        node.class.access & ACC_INTERFACE != 0
            || beans::stereotype(&self.program.index, &node.class)
            || node.class.fields.iter().any(holds)
    }

    fn is_own_read(&self, flow: &MethodFlow, at: usize) -> bool {
        flow.is(at, GETFIELD) && flow.operands(at).first().is_some_and(|object| self.is_this(flow, Some(object)))
    }

    pub(super) fn is_this(&self, flow: &MethodFlow, value: Option<Sources<'_>>) -> bool {
        flow.def().access & ACC_STATIC == 0 && Origins::new(flow).identity(value).parameters.contains(0)
    }

    /// Whether a value comes out of a field of `this`, directly or through calls on what came out.
    pub(super) fn own_field(&self, flow: &MethodFlow, value: Option<Sources<'_>>) -> bool {
        Origins::new(flow).depends_on(value, |at| self.is_own_read(flow, at))
    }
}
