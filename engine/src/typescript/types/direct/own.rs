//! The checker a session asks. The session that loaded the program takes the one the program's pool keeps for the
//! API. Every further session of that program has one of its own: a checker answers one question at a time, and a
//! program is made to be read by many.
use std::ops::{Deref, DerefMut};
use tsrs_checker::{Checker, new_checker};
use tsrs_compiler::{CheckerHandle, PooledChecker, Program};
use tsrs_core::arena::{Region, RegionScope};
use tsrs_core::context::Context;

const FIRST_CHUNK: usize = 1 << 20;

/// A checker with the memory it fills. The checker goes first: it points into the region.
pub struct Own {
    checker: PooledChecker,
    region: Region,
}

impl Own {
    pub fn of(program: &'static Program) -> Own {
        let region = Region::new(FIRST_CHUNK);
        let entered = region.enter();
        let checker = PooledChecker::new(new_checker(program));
        drop(entered);
        Own { checker, region }
    }

    /// Whether the program keeps something that lies in this checker's memory, such as a diagnostic.
    pub fn is_needed_by_program(&self) -> bool {
        self.region.escaped()
    }
}

/// The checker for the time of one question. What it allocates meanwhile goes to its own memory.
pub enum Asked {
    Pooled(CheckerHandle),
    Own(RegionScope, Box<Own>),
}

impl Asked {
    pub fn of(own: Option<Box<Own>>, program: &'static Program, context: &Context) -> Asked {
        match own {
            Some(own) => Asked::Own(own.region.enter(), own),
            None => Asked::Pooled(program.get_type_checker(context)),
        }
    }

    pub fn done(self) -> Option<Box<Own>> {
        match self {
            Asked::Pooled(_) => None,
            Asked::Own(entered, own) => {
                drop(entered);
                Some(own)
            }
        }
    }
}

impl Deref for Asked {
    type Target = Checker;

    fn deref(&self) -> &Checker {
        match self {
            Asked::Pooled(checker) => checker,
            Asked::Own(_, own) => &own.checker,
        }
    }
}

impl DerefMut for Asked {
    fn deref_mut(&mut self) -> &mut Checker {
        match self {
            Asked::Pooled(checker) => checker,
            Asked::Own(_, own) => &mut own.checker,
        }
    }
}
