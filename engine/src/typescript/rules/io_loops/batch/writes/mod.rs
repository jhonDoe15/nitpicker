//! `writeSuggestion`: a `for...of` loop that only awaits one write per item becomes a loop over chunks of the
//! items: a TypeORM `update`/`delete` by `In(part)` (`batchWrite`), or one `insert`/`createMany` per chunk
//! (`batchInsert`).
mod inserts;
mod keyed;

use super::imports::ImportEdit;
use super::loops::LoopCall;
use super::loops::invariants::{Repeated, is_invariant};
use super::orm::OrmCall;
use super::text::{CHUNK, indent_of};
use super::{Ask, Batch};
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::has_comment_in;
use crate::typescript::rules::support::view::Node;

const NAME_BASES: [&str; 6] = ["rows", "index", "part", "row", "keys", "group"];

pub struct WriteSite<'s, 'v> {
    pub call: Node<'v>,
    pub found: &'s LoopCall<'v>,
    pub orm: &'s OrmCall<'v>,
    pub repeated: Repeated<'v>,
    pub statement: Node<'v>,
}

/// How a chunked loop reads its items: the list, the chunk size, lines before the loop, and the statement per
/// chunk.
pub struct Chunking<'f> {
    pub source: String,
    pub size: u32,
    pub prelude: Vec<String>,
    pub statement: &'f dyn Fn(&str) -> String,
}

impl<'v> Ask<'_, '_, 'v> {
    /// `writeStatement`: the loop's only statement is `await call;`, unlabeled and with no comment.
    fn write_statement(&self, call: Node, found: &LoopCall<'v>) -> Option<Node<'v>> {
        let statement = found.looped?;
        let only = found.statement;
        let count = if found.body.is("BlockStatement") {
            found.body.nodes("body").len()
        } else {
            1
        };
        let unused = only.is("ExpressionStatement")
            && only.node("expression").is_some_and(|expression| {
                expression.is("AwaitExpression") && expression.node("argument") == Some(call)
            });
        let labeled = statement.parent().is_some_and(|parent| parent.is("LabeledStatement"));
        let fits =
            unused && count == 1 && !labeled && !has_comment_in(self.context, statement.start(), statement.end());
        fits.then_some(statement)
    }

    /// `chunkedLoop`.
    pub fn chunked_loop(&self, site: &WriteSite<'_, 'v>, chunking: Chunking) -> Option<String> {
        let [_, index, part, ..] = self.free_names(site.found.hoist_before, NAME_BASES)?;
        let indent = indent_of(self.text, site.statement);
        let size = chunking.size;
        let source = chunking.source;
        let mut lines = chunking.prelude;
        lines.extend([
            format!("for (let {index} = 0; {index} < {source}.length; {index} += {size}) {{"),
            format!("  const {part} = {source}.slice({index}, {index} + {size});"),
            format!("  {}", (chunking.statement)(&part)),
            "}".to_string(),
        ]);
        Some(lines.join(&format!("\n{indent}")))
    }

    fn keyed_suggestion(&self, site: &WriteSite<'_, 'v>) -> Option<Batch> {
        let write = self.typeorm_write(site);
        let names = self.free_names(site.found.hoist_before, NAME_BASES);
        let (write, names) = (write?, names?);
        let iterable = self.source(site.found.iterable);
        let item = site.found.item.as_str();
        let key = self.source(write.key_expression);
        let direct = key == item;
        let keys = &names[4];
        let statement = |part: &str| format!("await {};", write.call_text(self.text, part));
        let block = self.chunked_loop(
            site,
            Chunking {
                source: if direct { iterable.to_string() } else { keys.clone() },
                size: CHUNK,
                prelude: if direct {
                    Vec::new()
                } else {
                    vec![format!("const {keys} = {iterable}.map(({item}) => {key});")]
                },
                statement: &statement,
            },
        );
        let imported = self.importing_name(&[site.orm.package.as_str()], "In", &[site.call]);
        let (block, imported) = (block?, imported?);
        let replace = Edit::replace(site.statement.start(), site.statement.end(), block);
        let edits = match imported {
            ImportEdit::Present => vec![replace],
            ImportEdit::Added(import) => vec![import, replace],
        };
        Some(Batch {
            message_id: "batchWrite",
            edits,
        })
    }

    /// `writeSuggestion`; `None` too when the compiler refused.
    pub fn write_suggestion(&mut self, call: Node<'v>, orm: &OrmCall<'v>, found: &LoopCall<'v>) -> Option<Batch> {
        let statement = self.write_statement(call, found)?;
        let repeated = Repeated {
            range: found.range,
            body: found.body,
            target: call,
            except: None,
        };
        if !is_invariant(self.scopes, orm.receiver, &repeated) {
            return None;
        }
        let site = WriteSite {
            call,
            found,
            orm,
            repeated,
            statement,
        };
        match self.keyed_suggestion(&site) {
            Some(batch) => Some(batch),
            None => self.insert_suggestion(&site),
        }
    }
}
