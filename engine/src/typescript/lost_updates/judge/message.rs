//! What a finding says: the numbers, the harm, why the code does not help, and the fix of the library.
use super::{Hit, Write};
use crate::typescript::lost_updates::eval::Machine;
use crate::typescript::lost_updates::value::Library;

pub struct Finding {
    pub text: String,
    /// The sums that are written, to tell whether the function gives them back.
    pub sums: Vec<usize>,
    /// What to add when it does.
    pub taken: bool,
}

const BY_HAND: &str = "Read the row with `SELECT … FOR UPDATE` in the same transaction, or put the old value into the \
                       `where` of an `updateMany` and try again when its `count` is 0.";

const LOCKED: &str = "Read the row with `SELECT … FOR UPDATE` in the same transaction, or put the old value into \
                      the condition of the update and try again when it changed no row.";

fn listed(items: &[String]) -> String {
    match items.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => items.concat(),
    }
}

impl Machine<'_> {
    fn fix(&self, write: &Write, hits: &[(String, Hit)]) -> String {
        let (column, hit) = &hits[0];
        let sign = if hit.part.down { "-" } else { "+" };
        let library = write.client.library;
        let document = matches!(library, Library::Mongoose | Library::Mongo);
        if hits.iter().any(|(_, hit)| hit.derived.clamped || hit.derived.averaged) {
            return if document {
                "Put the old value into the filter of the update, and try again when it changed no document.".into()
            } else {
                match library {
                    Library::Prisma => BY_HAND.into(),
                    Library::Supabase => "Do it in a database function called with `rpc`.".into(),
                    Library::Firestore => "Do it inside `runTransaction`.".into(),
                    _ => LOCKED.into(),
                }
            };
        }
        let step = |down: bool| if down { "decrement" } else { "increment" };
        let how = step(hit.part.down);
        let owner = &write.owner;
        let what = match library {
            Library::Prisma => {
                let each: Vec<String> = hits
                    .iter()
                    .map(|(column, hit)| format!("`{column}: {{ {}: … }}`", step(hit.part.down)))
                    .collect();
                listed(&each)
            }
            Library::Drizzle => format!("``{column}: sql`${{{owner}.{column}}} {sign} …` ``"),
            Library::TypeOrm => format!("`{how}(…, '{column}', …)` of the repository"),
            Library::Sequelize => {
                let row = hit.part.shown.split_once('.').map_or(owner.as_str(), |(row, _)| row);
                format!("`{row}.{how}('{column}', …)`")
            }
            Library::Mikro => format!(
                "``{column}: raw('{column} {sign} ?', […])`` in `nativeUpdate`, or give `{owner}` a version property"
            ),
            Library::Mongoose | Library::Mongo => format!("`$inc: {{ {column}: … }}` in `updateOne`"),
            Library::Knex => format!("`{how}('{column}', …)`"),
            Library::Kysely => format!("`{column}: eb('{column}', '{sign}', …)`"),
            Library::Supabase => "a database function called with `rpc`".to_string(),
            Library::Firestore => format!("`{column}: increment(…)`"),
            Library::Sql => format!("`SET {column} = {column} {sign} …`"),
        };
        let mut fix = format!("Let the database do the sum: {what}.");
        let limited = hits
            .iter()
            .any(|(_, hit)| hit.part.down && self.rows[hit.part.row].limited.contains(&hit.part.column));
        if library == Library::Prisma && limited && write.limits.is_empty() {
            fix.push_str(" Put the limit into the `where` of an `updateMany` too, and stop when its `count` is 0.");
        }
        fix
    }

    pub fn finding(&mut self, write: &Write, hits: Vec<(String, Hit)>) -> Finding {
        let mut shown: Vec<String> = hits.iter().map(|(_, hit)| format!("`{}`", hit.part.shown)).collect();
        shown.dedup();
        let are = if shown.len() > 1 {
            "were read earlier and are"
        } else {
            "was read earlier and is"
        };
        let mut text = format!(
            "{} {are} written back here, so when two requests do this at the same moment, one of the two changes is \
             lost.",
            listed(&shown)
        );
        if let Some(reason) = hits.iter().find_map(|(_, hit)| hit.reason.as_ref()) {
            text.push(' ');
            text.push_str(reason);
        }
        text.push(' ');
        text.push_str(&self.fix(write, &hits));
        Finding {
            text,
            sums: hits.iter().map(|(_, hit)| hit.id).collect(),
            taken: write.client.library == Library::Prisma,
        }
    }
}
