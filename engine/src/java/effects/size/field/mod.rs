mod empty;
mod kept;

use super::across::{Named, key};
use super::{Frame, STEPS, Size, Sizes};
use crate::java::bytecode::class::{ACC_STATIC, ClassFile, Method};
use crate::java::bytecode::code::opcodes::GETFIELD;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::index::ACC_PRIVATE;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use std::rc::Rc;

impl Sizes<'_> {
    fn followed(&self, member: &Member) -> bool {
        let Some(node) = self.program.index.node(&member.owner) else {
            return false;
        };
        let class = &node.class;
        let plain = class.visible_annotations.is_empty() && self.program.index.implementations(&class.name).is_empty();
        let private = class.fields.iter().any(|field| {
            field.name == member.name
                && field.access & ACC_PRIVATE != 0
                && field.access & ACC_STATIC == 0
                && field.visible_annotations.is_empty()
        });
        plain && private
    }

    pub(super) fn read_field(&self, flow: &MethodFlow, at: usize) -> Option<Named> {
        flow.is(at, GETFIELD)
            .then(|| flow.field(at))
            .flatten()
            .map(|member| key(member))
    }

    pub(super) fn field(&self, flow: &MethodFlow, at: usize, depth: usize) -> Size {
        let Some(member) = flow.field(at) else {
            return Size::Unknown;
        };
        let field = key(member);
        if !self.followed(member) || !self.kept_everywhere(&field) {
            return Size::Unknown;
        }
        if !self.active.borrow_mut().insert(field.clone()) {
            return Size::Unknown;
        }
        let stores = self.places().stores.get(&field).map_or(&[][..], Vec::as_slice);
        let found: Vec<Size> = stores
            .iter()
            .filter_map(|(site, put)| {
                let frame = Frame::writing(site.clone());
                let value = site.operands(*put).get(1).copied();
                (!self.nothing(&frame, value)).then(|| self.value(&frame, value, depth + 1))
            })
            .collect();
        self.active.borrow_mut().remove(&field);
        match Size::all(found) {
            Size::Fixed => Size::Unknown,
            other => other,
        }
    }

    fn kept_everywhere(&self, field: &Named) -> bool {
        if let Some(known) = self.fields.borrow().get(field) {
            return *known;
        }
        let kept = self.kept_field(field, &mut Default::default());
        if kept || self.steps.get() <= STEPS {
            self.fields.borrow_mut().insert(field.clone(), kept);
        }
        kept
    }

    pub(super) fn undispatched(&self, class: &ClassFile, def: &Method) -> bool {
        let rooted = class
            .super_name
            .as_deref()
            .is_none_or(|name| matches!(name, "java/lang/Object" | "java/lang/Record"));
        def.access & (ACC_PRIVATE | ACC_STATIC) != 0
            || &*def.name == "<init>"
            || rooted && class.interfaces.is_empty() && self.program.index.implementations(&class.name).is_empty()
    }

    pub(super) fn unreachable_writer(&self, flow: &MethodFlow) -> bool {
        let def = flow.def();
        let class = &flow.owner.class;
        let creatable = class
            .methods
            .iter()
            .any(|method| &*method.name == "<init>" && &*method.desc == "()V");
        let member = (class.name.clone(), def.name.clone(), def.desc.clone());
        let places = self.places();
        !creatable
            && &*def.name != "<init>"
            && def.visible_annotations.is_empty()
            && self.undispatched(class, def)
            && !places.sites.contains_key(&member)
            && !places.referred.contains(&member)
    }

    pub(super) fn skipped(&self, frame: &Frame<'_>, at: usize) -> bool {
        let cycle = self
            .read_field(&frame.flow, at)
            .is_some_and(|field| self.active.borrow().contains(&field));
        cycle || self.empty(&frame.flow, at, 0)
    }

    pub(super) fn unchanged(&self, frame: &Frame<'_>, mine: &dyn Fn(Option<Sources<'_>>) -> bool) -> bool {
        let flow: &Rc<MethodFlow> = &frame.flow;
        if frame.writing {
            self.kept(flow, mine, &mut Default::default())
        } else {
            self.untouched(flow, mine)
        }
    }
}
