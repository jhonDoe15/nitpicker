//! What a call of a known package does to the world outside.
mod databases;
mod messages;

use super::callee::Callee;
use super::things::Thing;
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use oxc_ast::AstKind;
use oxc_ast::ast::ObjectPropertyKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Power {
    /// A second run adds something: another row, another mail, another charge.
    Once,
    /// `Once`, with a key that is made anew for each try.
    FreshKey,
    /// Adds something once: the row names its own id, so that a second one is refused.
    Refused,
    /// Ends the same however often it runs.
    Same,
    /// A value in a cache or a counter: nobody is misled when it is late, but a counter goes up twice.
    Counter,
    /// A paid answer of a model.
    Model,
    /// A paid run of many answers of a model.
    ModelSteps,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Row,
    Mail,
    Text,
    Chat,
    Money,
    Job,
    Counter,
    Model,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Act {
    pub power: Power,
    pub kind: Kind,
}

impl Act {
    pub fn of(power: Power, kind: Kind) -> Option<Act> {
        Some(Act { power, kind })
    }
}

const FRESH: [&str; 8] = ["randomUUID", "uuid", "uuidv4", "v4", "v7", "nanoid", "now", "random"];

impl<'w> World<'w> {
    pub fn act(&self, call: At<'w>) -> Option<Act> {
        match self.callee(call) {
            Callee::Method { thing: Thing { lib, .. }, names } => {
                databases::act(self, lib, &names, call).or_else(|| messages::method(self, lib, &names, call))
            }
            Callee::Package { package, path } => messages::package(self, &package, &path, call),
            _ => None,
        }
    }

    /// Whether code makes a value that is another one each time.
    pub fn is_fresh(&self, at: At<'w>) -> bool {
        let makes = |inner: At<'w>| {
            matches!(inner.kind(), AstKind::CallExpression(_)) && FRESH.contains(&inner.called())
                || matches!(inner.kind(), AstKind::NewExpression(_))
                    && inner.callee().is_some_and(|it| it.text() == "Date")
        };
        at.all().any(makes)
    }

    /// `Once` for a call whose options hold a key under one of these names, unless the key is new each time.
    pub fn keyed(&self, call: At<'w>, options: Option<At<'w>>, keys: &[&str]) -> Power {
        let object = options.and_then(|options| self.object(options));
        let Some(key) = keys.iter().find_map(|key| self.property(object?, key)) else { return Power::Once };
        match self.held(key, call) {
            Some(made) if self.is_fresh(made) => Power::FreshKey,
            _ => Power::Same,
        }
    }

    /// The expression that makes a value on each run of a call: a value made before the loop is none.
    fn held(&self, key: At<'w>, call: At<'w>) -> Option<At<'w>> {
        let made = match key.name().map(|name| name.declaration()) {
            Some(declared) => match declared.kind() {
                AstKind::VariableDeclarator(it) => it.init.as_ref().map(|init| declared.to(init))?,
                _ => return None,
            },
            None => key,
        };
        let around = |at: At<'w>| at.ancestors().find(|above| above.is_function() || above.is_loop());
        (around(made) == around(call)).then_some(made)
    }

    /// Whether a value that code writes depends on what was there: `{ increment: 1 }`.
    pub fn adds(&self, data: At<'w>, words: &[&str]) -> bool {
        data.all().any(|inner| match inner.kind() {
            AstKind::ObjectExpression(it) => it.properties.iter().any(|property| match property {
                ObjectPropertyKind::ObjectProperty(it) => words.iter().any(|word| it.key.is_specific_static_name(word)),
                ObjectPropertyKind::SpreadProperty(_) => false,
            }),
            _ => false,
        })
    }
}
