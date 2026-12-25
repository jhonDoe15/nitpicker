//! What `ClassFile` leaves out and a pass over annotations still needs: the record components of a class and the
//! types of the type annotations on the class, its fields and its methods (`Runtime(In)VisibleTypeAnnotations`),
//! in the order ASM visits them: visible ones first. Type annotations inside method bodies are not read.
use super::annotations;
use super::class::{attributes, skip_members};
use super::pool::{Malformed, Pool, Read};
use std::sync::Arc;

#[derive(Debug, Default)]
pub struct RecordComponent {
    pub name: Arc<str>,
    pub desc: Arc<str>,
    pub annotations: Vec<Arc<str>>,
    pub type_annotations: Vec<Arc<str>>,
}

#[derive(Debug, Default)]
pub struct Extras {
    pub class: Vec<Arc<str>>,
    pub fields: Vec<Vec<Arc<str>>>,
    pub methods: Vec<Vec<Arc<str>>>,
    pub records: Vec<RecordComponent>,
}

#[derive(Default)]
struct TypeAnnotations {
    visible: Vec<Arc<str>>,
    invisible: Vec<Arc<str>>,
}

impl TypeAnnotations {
    fn take(&mut self, pool: &Pool, name: &str, at: usize) -> Read<()> {
        match name {
            "RuntimeVisibleTypeAnnotations" => self.visible = descriptors(pool, at)?,
            "RuntimeInvisibleTypeAnnotations" => self.invisible = descriptors(pool, at)?,
            _ => {}
        }
        Ok(())
    }

    fn all(self) -> Vec<Arc<str>> {
        self.visible.into_iter().chain(self.invisible).collect()
    }
}

fn target_size(pool: &Pool, kind: u8, at: usize) -> Read<usize> {
    Ok(match kind {
        0x00 | 0x01 | 0x16 => 1,
        0x10 | 0x11 | 0x12 | 0x17 | 0x42..=0x46 => 2,
        0x13..=0x15 => 0,
        0x40 | 0x41 => 2 + 6 * usize::from(pool.u2(at)?),
        0x47..=0x4b => 3,
        _ => return Err(Malformed("unknown type annotation target")),
    })
}

fn descriptors(pool: &Pool, at: usize) -> Read<Vec<Arc<str>>> {
    let mut found = Vec::new();
    let mut at_now = at + 2;
    for _ in 0..pool.u2(at)? {
        let kind = pool.u1(at_now)?;
        at_now += 1 + target_size(pool, kind, at_now + 1)?;
        at_now += 1 + 2 * usize::from(pool.u1(at_now)?);
        found.push(pool.text(at_now)?);
        at_now = annotations::skip_annotation(pool, at_now)?;
    }
    Ok(found)
}

fn members(pool: &Pool, at: usize) -> Read<Vec<Vec<Arc<str>>>> {
    let mut found = Vec::new();
    let mut at_now = at + 2;
    for _ in 0..pool.u2(at)? {
        let mut seen = TypeAnnotations::default();
        at_now = attributes(pool, at_now + 6, |name, body, _| seen.take(pool, name, body))?;
        found.push(seen.all());
    }
    Ok(found)
}

fn record_component(pool: &Pool, at: usize) -> Read<(RecordComponent, usize)> {
    let mut component = RecordComponent {
        name: pool.text(at)?,
        desc: pool.text(at + 2)?,
        ..RecordComponent::default()
    };
    let (mut visible, mut invisible, mut types) = (Vec::new(), Vec::new(), TypeAnnotations::default());
    let end = attributes(pool, at + 4, |name, body, _| {
        match name {
            "RuntimeVisibleAnnotations" => visible = annotations::list(pool, body)?,
            "RuntimeInvisibleAnnotations" => invisible = annotations::list(pool, body)?,
            _ => {}
        }
        types.take(pool, name, body)
    })?;
    component.annotations = visible
        .into_iter()
        .chain(invisible)
        .map(|annotation| annotation.desc)
        .collect();
    component.type_annotations = types.all();
    Ok((component, end))
}

fn records(pool: &Pool, at: usize) -> Read<Vec<RecordComponent>> {
    let mut found = Vec::new();
    let mut at_now = at + 2;
    for _ in 0..pool.u2(at)? {
        let (component, end) = record_component(pool, at_now)?;
        found.push(component);
        at_now = end;
    }
    Ok(found)
}

pub fn read(data: &[u8]) -> Read<Extras> {
    let pool = Pool::new(data)?;
    let header = pool.header;
    let fields_at = header + 8 + 2 * usize::from(pool.u2(header + 6)?);
    let methods_at = skip_members(&pool, fields_at)?;
    let attributes_at = skip_members(&pool, methods_at)?;
    let mut extras = Extras {
        fields: members(&pool, fields_at)?,
        methods: members(&pool, methods_at)?,
        ..Extras::default()
    };
    let mut types = TypeAnnotations::default();
    attributes(&pool, attributes_at, |name, body, _| {
        if name == "Record" {
            extras.records = records(&pool, body)?;
        }
        types.take(&pool, name, body)
    })?;
    extras.class = types.all();
    Ok(extras)
}
