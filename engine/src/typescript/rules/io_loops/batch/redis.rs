//! `mgetSuggestion`: `const value = await redis.get(key)` in a loop becomes one `mget` (ioredis) or `mGet`
//! (node-redis) per chunk of keys before the loop, into a map the loop reads.
use super::loops::effects::is_always_reached;
use super::loops::invariants::{Repeated, is_invariant};
use super::loops::{LoopCall, result_declarator};
use super::orm::{Orm, OrmCall};
use super::text::{CHUNK, indent_of, is_typescript_file};
use super::{Ask, Batch};
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::has_comment_in;
use crate::typescript::rules::support::view::Node;
use crate::typescript::types::tables::{kind as k, type_flags};
use oxc_syntax::identifier::is_identifier_part;
use std::borrow::Cow;

struct Site<'s, 'v> {
    found: &'s LoopCall<'v>,
    orm: &'s OrmCall<'v>,
    declarator: Node<'v>,
    key: Node<'v>,
}

fn repeated<'v>(found: &LoopCall<'v>, call: Node<'v>, except: Option<String>) -> Repeated<'v> {
    Repeated {
        range: found.range,
        body: found.body,
        target: call,
        except,
    }
}

impl<'v> Ask<'_, '_, 'v> {
    fn key_of(&self, call: Node<'v>, found: &LoopCall<'v>) -> Option<Node<'v>> {
        let arguments = call.list("arguments");
        let key = arguments
            .first()
            .copied()
            .flatten()
            .filter(|key| arguments.len() == 1 && !key.is("SpreadElement"))?;
        let stable = is_invariant(self.scopes, key, &repeated(found, call, Some(found.item.clone())));
        let string = stable
            && is_always_reached(found)
            && self
                .types
                .borrow_mut()
                .has_only_type_flags(key, type_flags::STRING_LIKE);
        string.then_some(key)
    }

    fn value_type(&self, declarator: Node) -> Option<String> {
        let id = declarator.node("id")?;
        let after = &self.context.file.text[id.start() as usize..id.end() as usize];
        let end = after.find(|c| !(is_identifier_part(c) || matches!(c, '\\' | '{' | '}')));
        let written = &after[..end.unwrap_or(after.len())];
        let mut types = self.types.borrow_mut();
        let handle = types.handle_at(Some(k::IDENTIFIER), id.start(), id.start() + written.len() as u32)?;
        let kind = types.type_at_handle(&handle)?;
        types.printed_type(&kind, &handle)
    }

    fn mget_lines(&self, site: &Site<'_, 'v>, names: &[String; 7]) -> Vec<String> {
        let method = if site.orm.orm == Orm::Ioredis { "mget" } else { "mGet" };
        let iterable = self.source(site.found.iterable);
        let item = site.found.item.as_str();
        let key = self.source(site.key);
        let direct = key == item;
        let typed = if is_typescript_file(self.context.file.path) {
            self.value_type(site.declarator)
        } else {
            None
        };
        let generic = typed.map_or_default(|typed| format!("<string, {typed}>"));
        let [map, keys, index, part, values, offset, key_name] = names;
        let list = if direct { iterable } else { keys.as_str() };
        let receiver = self.source(site.orm.receiver);
        let mut lines = if direct {
            Vec::new()
        } else {
            vec![format!("const {keys} = {iterable}.map(({item}) => {key});")]
        };
        lines.extend([
            format!("const {map} = new Map{generic}();"),
            format!("for (let {index} = 0; {index} < {list}.length; {index} += {CHUNK}) {{"),
            format!("  const {part} = {list}.slice({index}, {index} + {CHUNK});"),
            format!("  const {values} = await {receiver}.{method}({part});"),
            format!("  for (const [{offset}, {key_name}] of {part}.entries()) {{"),
            format!("    {map}.set({key_name}, {values}[{offset}] ?? null);"),
            "  }".to_string(),
            "}".to_string(),
        ]);
        lines
    }

    /// `mgetSuggestion`.
    pub fn mget_suggestion(&self, call: Node<'v>, orm: &OrmCall<'v>, found: &LoopCall<'v>) -> Option<Batch> {
        let declarator = result_declarator(found, call);
        let key = self.key_of(call, found);
        let (declarator, key) = (declarator?, key?);
        let awaited = declarator.node("init")?;
        let fits = orm.method == "get"
            && is_invariant(self.scopes, orm.receiver, &repeated(found, call, None))
            && !has_comment_in(self.context, awaited.start(), awaited.end());
        if !fits {
            return None;
        }
        let site = Site {
            found,
            orm,
            declarator,
            key,
        };
        let base = declarator
            .node("id")
            .filter(|id| id.is("Identifier"))
            .and_then(|id| id.name())
            .map_or_else(|| "value".to_string(), Cow::into_owned);
        let names = self.free_names(
            found.hoist_before,
            [
                &format!("{base}ByKey"),
                "keys",
                "index",
                "part",
                "values",
                "offset",
                "key",
            ],
        )?;
        let indent = indent_of(self.text, found.hoist_before);
        let block = format!(
            "{}\n{indent}",
            self.mget_lines(&site, &names).join(&format!("\n{indent}"))
        );
        let read = format!("{}.get({}) ?? null", names[0], self.source(key));
        Some(Batch {
            message_id: "batchMget",
            edits: vec![
                Edit::insert(found.hoist_before.start(), block),
                Edit::replace(awaited.start(), awaited.end(), read),
            ],
        })
    }
}
