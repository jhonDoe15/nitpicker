//! The generic signatures of a class file as text, for readers that want them as written and not the model.
use super::{ACC_INTERFACE, Input};
use crate::java::types::annotation_values::modified_utf8;

/// What a generic signature of a class file belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::java::types) enum Member {
    Class,
    Field,
    Method,
}

/// A class file's internal name and the raw text of its `Signature` attributes.
pub(in crate::java::types) struct Signatures {
    pub name: String,
    pub signatures: Vec<(Member, String)>,
    /// The name of the member each signature belongs to, in the same order; the class's own name for its signature.
    pub members: Vec<String>,
    /// The access flags of the member each signature belongs to, in the same order; the class's own for its signature.
    pub access: Vec<u16>,
    pub interface: bool,
}

impl Signatures {
    /// Reads the attributes of a member. `name` is only read for one with a signature.
    fn add(
        &mut self,
        input: &mut Input,
        (member, access): (Member, u16),
        name: impl FnOnce(&Input) -> Option<String>,
    ) -> Option<()> {
        if let Some(text) = input.signature_attribute()? {
            self.signatures.push((member, text));
            self.members.push(name(input)?);
            self.access.push(access);
        }
        Some(())
    }
}

impl Input<'_> {
    fn name(&self, index: u16) -> Option<String> {
        modified_utf8(self.pool.utf8(index)?)
    }

    /// The `Signature` attribute among the attributes at the reader, if any; the reader ends after all of them.
    fn signature_attribute(&mut self) -> Option<Option<String>> {
        let mut found = None;
        for _ in 0..self.reader.u2()? {
            let name = self.pool.utf8(self.reader.u2()?);
            let length = self.reader.u4()? as usize;
            let end = self.reader.at.checked_add(length)?;
            if name == Some(b"Signature".as_slice()) {
                let text = self.reader.u2()?;
                found = modified_utf8(self.pool.utf8(text)?);
            }
            self.reader.at = end;
            (end <= self.reader.data.len()).then_some(())?;
        }
        Some(found)
    }
}

/// The internal name and every generic signature of the class, its fields and its methods.
pub(in crate::java::types) fn signatures(data: &[u8]) -> Option<Signatures> {
    let mut input = Input::open(data)?;
    let access = input.reader.u2()?;
    let own = input.reader.u2()?;
    let name = modified_utf8(input.pool.internal(own)?)?;
    input.reader.skip(2)?;
    let interfaces = usize::from(input.reader.u2()?);
    input.reader.skip(interfaces * 2)?;
    let mut found = Signatures {
        name: name.clone(),
        signatures: Vec::new(),
        members: Vec::new(),
        access: Vec::new(),
        interface: access & ACC_INTERFACE != 0,
    };
    for member in [Member::Field, Member::Method] {
        for _ in 0..input.reader.u2()? {
            let held = input.reader.u2()?;
            let index = input.reader.u2()?;
            input.reader.skip(2)?;
            found.add(&mut input, (member, held), |input| input.name(index))?;
        }
    }
    found.add(&mut input, (Member::Class, access), |_| Some(name))?;
    Some(found)
}
