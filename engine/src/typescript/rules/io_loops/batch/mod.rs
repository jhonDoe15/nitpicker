//! `batchSuggestion`: the suggestion a per-item query offers, a batched form before the loop: one `findMany`,
//! `find`/`findBy` with `In`, `mget`, bulk `update`/`delete` or `createMany`/`insert` per chunk.
mod imports;
mod lookups;
pub(crate) mod loops;
pub mod orm;
mod redis;
mod text;
mod typed;
mod writes;

use crate::typescript::rules::Context;
use crate::typescript::rules::effects::summaries::State;
use crate::typescript::rules::held_scopes::owners::compiler_call;
use crate::typescript::rules::support::fixes::{Edit, Fixes, Suggestion};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use orm::Orm;
use std::cell::RefCell;

/// What the suggestions ask about the file: its text and comments, scopes, types, and what calls do.
pub struct Ask<'c, 'a, 'v> {
    pub context: &'c Context<'a, 'v>,
    pub text: &'a str,
    pub scopes: &'c Scopes<'a, 'v>,
    pub types: &'c RefCell<Types>,
    pub state: &'c mut State,
    /// `sourceType === 'module'` as ESLint reads the file: every file but a `.cjs` one.
    pub module: bool,
    pub program: Node<'v>,
}

/// A suggestion's message and edits.
pub struct Batch {
    pub message_id: &'static str,
    pub edits: Vec<Edit>,
}

impl<'v> Ask<'_, '_, 'v> {
    pub fn source(&self, node: Node) -> &str {
        &self.text[node.start() as usize..node.end() as usize]
    }

    /// `callEffects(call).size !== 0`; `None` when the compiler refused.
    pub fn has_effects(&mut self, call: Node) -> Option<bool> {
        let mut types = self.types.borrow_mut();
        let compiler = compiler_call(&mut types, call)?;
        Some(!self.state.call_effects(&mut types, &compiler).is_empty())
    }

    fn batch(&mut self, call: Node<'v>) -> Option<Batch> {
        let orm = self.orm_call(call)?;
        let found = self.loop_call(call)?;
        if !self.is_inert(&found, call)? {
            return None;
        }
        match orm.orm {
            Orm::Typeorm | Orm::Prisma => match self.lookup_suggestion(call, &orm, &found) {
                Some(batch) => Some(batch),
                None => self.write_suggestion(call, &orm, &found),
            },
            Orm::Ioredis | Orm::NodeRedis => self.mget_suggestion(call, &orm, &found),
        }
    }

    /// The batch suggestion of a reported call, none when no batched form fits.
    pub fn batch_suggestion(&mut self, call: Node<'v>) -> Fixes {
        let Some(batch) = self.batch(call) else {
            return Fixes::default();
        };
        Fixes {
            fix: Vec::new(),
            suggest: vec![Suggestion {
                message_id: batch.message_id.into(),
                data: None,
                edits: batch.edits,
            }],
        }
    }
}
