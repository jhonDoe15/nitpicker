use super::sources::many_type;
use super::{Frame, Size, Sizes};
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::code::opcodes::{ALOAD, ARETURN, GETFIELD, INVOKESTATIC, PUTFIELD};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::{Const, Member};
use crate::java::effects::classes::annotations::find;
use crate::java::effects::classes::index::ACC_PRIVATE;
use crate::java::effects::classes::store::Loaded;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

const BODY: &str = "Lorg/springframework/web/bind/annotation/RequestBody;";

type Sites = Vec<(Rc<MethodFlow>, usize)>;
pub(super) type Named = (Arc<str>, Arc<str>, Arc<str>);

#[derive(Default)]
pub(super) struct Places {
    lambdas: HashMap<usize, (Rc<MethodFlow>, usize)>,
    pub(super) sites: HashMap<Named, Sites>,
    pub(super) referred: HashSet<Named>,
    pub(super) stores: HashMap<Named, Sites>,
    pub(super) loads: HashMap<Named, Sites>,
    implemented: HashSet<String>,
}

pub(super) fn key(member: &Member) -> Named {
    (member.owner.clone(), member.name.clone(), member.desc.clone())
}

fn request_body(flow: &MethodFlow, position: usize) -> bool {
    let def = flow.def();
    let visible = def
        .visible_parameter_annotations
        .get(position)
        .map_or(&[][..], Vec::as_slice);
    find(BODY, visible, &[]).is_some()
}

impl Sizes<'_> {
    pub(super) fn places(&self) -> &Places {
        self.places.get_or_init(|| {
            let mut places = Places::default();
            for flow in self.program.all().iter() {
                for lambda in self.program.lambdas(flow).iter() {
                    for body in &lambda.bodies {
                        places
                            .lambdas
                            .entry(body.id)
                            .or_insert_with(|| (flow.clone(), lambda.index));
                    }
                }
                for at in 0..flow.len() {
                    if let Some(call) = flow.call(at) {
                        places.sites.entry(key(call)).or_default().push((flow.clone(), at));
                    }
                    if let Some(field) = flow.field(at) {
                        let of = match flow.opcode(at) {
                            opcode if opcode == i32::from(PUTFIELD) => Some(&mut places.stores),
                            opcode if opcode == i32::from(GETFIELD) => Some(&mut places.loads),
                            _ => None,
                        };
                        if let Some(of) = of {
                            of.entry(key(field)).or_default().push((flow.clone(), at));
                        }
                    }
                    if let Some(made) = flow.dynamic(at) {
                        let kind = descriptor::returns(&made.desc);
                        let kind = kind.strip_prefix('L').and_then(|kind| kind.strip_suffix(';'));
                        places.implemented.extend(kind.map(String::from));
                    }
                    let arguments = flow.dynamic(at).map(|made| &made.arguments);
                    if let Some(Const::Handle(handle)) = arguments.and_then(|arguments| arguments.get(1)) {
                        places.referred.insert(key(&handle.member));
                    }
                }
            }
            places
        })
    }

    pub(super) fn sent_in_request(&self, flow: &MethodFlow, value: Option<Sources<'_>>) -> bool {
        let identity = Origins::new(flow).identity(value);
        identity.terminals.is_empty()
            && (0..descriptor::argument_count(&flow.def().desc)).any(|position| {
                identity.parameters.contains(flow.parameter_slot(position)) && request_body(flow, position)
            })
    }

    pub(super) fn parameter(&self, frame: &Frame<'_>, position: usize, depth: usize) -> Size {
        let flow = &frame.flow;
        let kinds = descriptor::arguments(&flow.def().desc);
        if let Some((caller, at)) = frame.caller {
            return self.value(caller, caller.flow.argument(at, position), depth + 1);
        }
        let sent = request_body(flow, position) && kinds.get(position).is_some_and(|kind| many_type(self, kind));
        if let Some((outer, made)) = self.places().lambdas.get(&flow.id) {
            let receiver = usize::from(flow.def().access & ACC_STATIC == 0);
            let captured = outer.operands(*made);
            let value = captured.get(position + receiver).copied();
            let outer = Frame {
                flow: outer.clone(),
                caller: None,
                writing: frame.writing,
            };
            return self.value(&outer, value, depth + 1);
        }
        if flow.def().access & ACC_PRIVATE == 0 && !sent && !(frame.writing && self.only_called_here(flow)) {
            return Size::Unknown;
        }
        let member = (
            flow.owner.class.name.clone(),
            flow.def().name.clone(),
            flow.def().desc.clone(),
        );
        let places = self.places();
        if places.referred.contains(&member) && !sent {
            return Size::Unknown;
        }
        let sites = places.sites.get(&member).map_or(&[][..], Vec::as_slice);
        let request = sent.then(|| Size::data("request body", false));
        let found = sites.iter().map(|(site, at)| {
            let site_frame = Frame {
                flow: site.clone(),
                caller: None,
                writing: frame.writing,
            };
            self.value(&site_frame, site.argument(*at, position), depth + 1)
        });
        Size::all(request.into_iter().chain(found))
    }

    fn only_called_here(&self, flow: &MethodFlow) -> bool {
        let def = flow.def();
        let class = &flow.owner.class;
        def.visible_annotations.is_empty() && self.undispatched(class, def)
    }

    pub(super) fn plain_getter(&self, call: &Member) -> bool {
        let Some((node, method)) = self.program.declaration(&call.owner, &call.name, &call.desc) else {
            return false;
        };
        if node.method(method).code.is_none() {
            return false;
        }
        let flow = self.program.flow(&node, method);
        let steps: Vec<i32> = (0..flow.len())
            .map(|at| flow.opcode(at))
            .filter(|opcode| *opcode >= 0)
            .collect();
        steps == [ALOAD, GETFIELD, ARETURN].map(i32::from)
    }

    pub(super) fn target(&self, flow: &MethodFlow, at: usize) -> Option<(Arc<Loaded>, usize)> {
        let call = flow.call(at)?;
        let (owner, name, desc) = (&*call.owner, &*call.name, &*call.desc);
        let program = self.program;
        if flow.is(at, INVOKESTATIC) || program.sealed(owner, name, desc) {
            return program.declaration(owner, name, desc);
        }
        let own = program.index.node(owner).into_iter();
        if self
            .places()
            .implemented
            .iter()
            .any(|kind| program.index.is_subtype(kind, owner))
        {
            return None;
        }
        let mut bodies: Vec<(Arc<Loaded>, usize)> = own
            .chain(program.index.implementations(owner))
            .filter_map(|node| program.declaration(&node.class.name, name, desc))
            .filter(|(node, method)| node.method(*method).code.is_some())
            .collect();
        bodies.dedup_by(|first, second| first.0.class.name == second.0.class.name);
        (bodies.len() == 1).then(|| bodies.remove(0))
    }

    pub(super) fn returned(&self, frame: &Frame<'_>, at: usize, depth: usize) -> Size {
        let flow = &frame.flow;
        let Some(call) = flow.call(at) else {
            return Size::Unknown;
        };
        if !many_type(self, descriptor::returns(&call.desc)) {
            return Size::Unknown;
        }
        let Some((declaring, method)) = self.target(flow, at) else {
            return Size::Unknown;
        };
        if declaring.method(method).code.is_none() {
            return Size::Unknown;
        }
        let body = self.program.flow(&declaring, method);
        let callee = Frame {
            flow: body,
            caller: Some((frame, at)),
            writing: frame.writing,
        };
        if !callee.flow.analyzed() {
            return Size::Unknown;
        }
        let returns = (0..callee.flow.len()).filter(|at| callee.flow.is(*at, ARETURN));
        Size::all(returns.map(|at| self.value(&callee, callee.flow.top(at), depth + 1)))
    }
}
