use super::exports::{Project, Target};
use crate::context::calls::{Argument, Call, Constant, Use};
use crate::typescript::calls::sites::IMPORTED;

const DEEPEST: usize = 16;

impl Project<'_> {
    fn constant(&self, from: usize, written: &Constant, depth: usize) -> Option<Constant> {
        let Some(rest) = written.strip_prefix(IMPORTED) else {
            return Some(written.clone());
        };
        if depth > DEEPEST {
            return None;
        }
        let mut parts = rest.split(IMPORTED);
        let (source, name, member) = (parts.next()?, parts.next()?, parts.next());
        let Target::Project(targets) = self.target(from, source) else {
            return None;
        };
        let (file, local) = targets.into_iter().find_map(|at| self.origin(at, name))?;
        let found = &self.files[*file];
        match member {
            Some(member) => {
                let shown = || Constant::member(format!("{local}.{member}"), found.file.clone());
                found.enums.contains(local).then(shown)
            }
            None => found
                .constants
                .get(local)
                .and_then(|value| self.constant(*file, value, depth + 1)),
        }
    }

    pub fn settle(&self, from: usize, call: &mut Call) {
        for argument in &mut call.args {
            if let Argument::Constant { value } = argument {
                match self.constant(from, value, 0) {
                    Some(found) => *value = found,
                    None => *argument = Argument::Opaque,
                }
            }
        }
        let settle =
            |value: &mut Option<Constant>| *value = value.take().and_then(|found| self.constant(from, &found, 0));
        if let Some(catch) = &mut call.catch {
            let given = catch.substitute.is_some();
            settle(&mut catch.substitute);
            catch.other |= given && catch.substitute.is_none();
        }
        for found in &mut call.uses {
            match found {
                Use::Default { value, .. } => settle(value),
                Use::Method { constants, .. } => constants.iter_mut().for_each(settle),
                Use::Passed { into, file, others, .. } => {
                    others.iter_mut().for_each(settle);
                    let Some(source) = file.as_deref().and_then(|file| file.strip_prefix(IMPORTED)) else {
                        continue;
                    };
                    let origin = match self.target(from, source) {
                        Target::Project(targets) => targets.into_iter().find_map(|at| self.origin(at, into)),
                        _ => None,
                    };
                    let settled = origin.map(|(at, local)| (self.files[*at].file.clone(), local.clone()));
                    *file = settled.map(|(declared, local)| {
                        *into = local;
                        declared
                    });
                }
                _ => {}
            }
        }
    }
}
