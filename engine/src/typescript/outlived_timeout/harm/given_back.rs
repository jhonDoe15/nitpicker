//! A connection or a lock that arrives after its timeout, when nobody is there to give it back.
use super::{Case, Found, Harm};
use crate::typescript::outlived_timeout::known::callee::Callee;
use crate::typescript::outlived_timeout::known::things::{Lib, Thing};
use crate::typescript::outlived_timeout::work::stops::is_closing;
use crate::typescript::outlived_timeout::world::at::{At, Name};
use oxc_ast::AstKind;

impl<'w> Case<'_, 'w> {
    pub fn lost(&self) -> Option<Found<'w>> {
        let work = self.work;
        if work.body.is_some() || work.is_followed || work.given.is_some() || self.is_script() {
            return None;
        }
        let Callee::Method { thing, names } = self.world.callee(work.site) else {
            return None;
        };
        let harm = match (thing.lib, names.as_slice()) {
            (Lib::PgPool, ["connect"]) if self.pool_waits(thing) => Harm::PoolConnectionLost { is_mysql: false },
            (Lib::MysqlPool, ["getConnection"]) if self.queues(thing) => Harm::PoolConnectionLost { is_mysql: true },
            (Lib::Mutex | Lib::Semaphore, ["acquire"]) => Harm::LockLost,
            (Lib::PgClient | Lib::RedisClient | Lib::ToolClient, ["connect"]) if self.is_own_client(thing) => {
                Harm::ClientLost
            }
            _ => return None,
        };
        Some(Found {
            harm,
            site: work.site,
            names: self.world.called(work.site),
        })
    }

    /// A script that ends by itself takes its connections with it.
    fn is_script(&self) -> bool {
        let text = self.wait.at.file.parsed.text;
        text.contains("process.exit(0)") && !["listen(", "process.on("].iter().any(|sign| text.contains(sign))
    }

    /// The options of a pool, when all of them are shown.
    fn options(&self, thing: Thing<'w>) -> Option<At<'w>> {
        let options = thing.made.argument(0)?;
        self.world.object(options).filter(|object| self.world.is_shown(*object))
    }

    /// Whether the pool waits for a connection for longer than the code does. Its default is to wait forever.
    fn pool_waits(&self, thing: Thing<'w>) -> bool {
        if !matches!(thing.made.kind(), AstKind::NewExpression(_)) {
            return false;
        }
        if thing.made.arguments().is_empty() {
            return true;
        }
        let Some(options) = self.options(thing) else {
            return false;
        };
        let Some(own) = self.world.property(options, "connectionTimeoutMillis") else {
            return true;
        };
        match (self.world.number(own), self.limit()) {
            (Some(own), Some(limit)) => own == 0.0 || own > limit,
            (Some(own), None) => own == 0.0,
            _ => false,
        }
    }

    /// `mysql2` has no limit for the wait, only a switch that refuses to wait at all.
    fn queues(&self, thing: Thing<'w>) -> bool {
        let refuses = |options| self.world.property(options, "waitForConnections").is_some();
        matches!(thing.made.kind(), AstKind::CallExpression(_))
            && !thing
                .made
                .argument(0)
                .and_then(|options| self.world.object(options))
                .is_some_and(refuses)
    }

    /// Whoever made the transport that the client connects through can close it.
    fn makes_transport(&self) -> bool {
        self.work
            .site
            .arguments()
            .into_iter()
            .filter(|argument| argument.is_name())
            .all(|argument| {
                let declared = argument.name().map(super::super::world::at::Name::declaration);
                declared.is_some_and(|declared| matches!(declared.kind(), AstKind::VariableDeclarator(_)))
            })
    }

    /// `this.clients.set(name, { client })`: other code can still close it.
    fn is_kept(&self, made: Name<'w>) -> bool {
        let site = self.work.site;
        made.uses()
            .into_iter()
            .filter(|used| used.span().end < self.wait.at.span().start && !site.holds(*used))
            .any(|used| {
                let around = used.up();
                match around.kind() {
                    AstKind::ObjectProperty(_) | AstKind::ArrayExpression(_) => true,
                    AstKind::AssignmentExpression(it) => around.to(&it.right).holds(used),
                    AstKind::CallExpression(_) => {
                        let method = around.callee().and_then(At::member).map(|(_, method)| method);
                        matches!(method, Some("set" | "push" | "add"))
                    }
                    _ => false,
                }
            })
    }

    /// `client = createClient(); return client;` in a helper: the module still has the client, and can close it.
    fn is_kept_by_its_maker(&self, made: At<'w>) -> bool {
        let Some(maker) = made.function() else { return true };
        if self.work.site.function() == Some(maker) {
            return false;
        }
        let is_outside = |place: At<'w>| place.name().is_none_or(|name| !maker.holds(name.declaration()));
        let around = made.up();
        let name = match around.kind() {
            AstKind::AssignmentExpression(it) if is_outside(around.to(&it.left)) => return true,
            AstKind::AssignmentExpression(it) => around.to(&it.left).name(),
            AstKind::VariableDeclarator(it) => it.id.get_binding_identifier().and_then(|bound| around.to(bound).name()),
            _ => None,
        };
        name.is_some_and(|name| {
            name.uses().into_iter().any(|used| match used.up().kind() {
                AstKind::AssignmentExpression(it) => {
                    let set = used.up();
                    set.to(&it.right).holds(used) && is_outside(set.to(&it.left))
                }
                AstKind::CallExpression(_) => matches!(used.up().called(), "set" | "push" | "add"),
                _ => false,
            })
        })
    }

    /// `try { await limited(client.connect()); } catch (error) { failure = error; } client.destroy();`
    fn is_closed_later(&self, made: Name<'w>) -> bool {
        let at = self.wait.at;
        let handled = at
            .ancestors()
            .take_while(|above| !above.is_function())
            .find_map(|above| match above.kind() {
                AstKind::TryStatement(it) if above.to(it.block.as_ref()).holds(at) => {
                    Some((above, above.to(it.handler.as_ref()?.body.as_ref())))
                }
                _ => None,
            });
        let Some((tried, handler)) = handled else { return false };
        self.world.exits(handler, None, None).falls
            && made.uses().into_iter().any(|used| {
                let closes = used.up().member().is_some_and(|(_, method)| is_closing(method));
                closes && !tried.holds(used) && used.span().start > tried.span().end
            })
    }

    /// A client that the function made itself, so that nothing else can close it.
    fn is_own_client(&self, thing: Thing<'w>) -> bool {
        let Some((client, _)) = self.work.site.callee().and_then(At::member) else {
            return false;
        };
        let Some(name) = client.name() else { return false };
        let declared = name.declaration();
        let is_local = self
            .work
            .site
            .function()
            .is_some_and(|function| function.holds(declared));
        let limited = thing
            .made
            .argument(0)
            .and_then(|options| self.world.object(options))
            .is_some_and(|options| self.world.property(options, "connectionTimeoutMillis").is_some());
        is_local
            && !self.is_kept(name)
            && !self.is_kept_by_its_maker(thing.made)
            && !self.is_closed_later(name)
            && !limited
            && self.makes_transport()
            && matches!(declared.kind(), AstKind::VariableDeclarator(_))
    }
}
