//! What keeps a second request from losing the change: transactions, locks, versions and conditions.
use super::rows::{moves_state, share_key};
use super::{Via, Write};
use crate::behaviours::{Answer, for_source};
use crate::typescript::lost_updates::eval::Machine;
use crate::typescript::lost_updates::names::{is_queue, plain, same_table};
use crate::typescript::lost_updates::project::databases::Database;
use crate::typescript::lost_updates::value::rows::{Held, Lock};
use crate::typescript::lost_updates::value::{Level, Library, Version};

/// Why the code does not help, or nothing when it has nothing to say.
type Reason = Option<String>;

fn told(reason: &str) -> Reason {
    Some(reason.to_string())
}

impl Machine<'_> {
    fn holds(&self, id: &str) -> bool {
        for_source(id, &self.project.sources[self.file].path) == Answer::Holds
    }

    /// The written row, or one with the key it is looked up by, is locked in this transaction.
    fn is_held(&self, locks: &[Held], row: usize, write: &Write, after_read: bool) -> bool {
        let read = &self.rows[row];
        locks.iter().any(|held| {
            let same_tx = write.tx == Some(held.tx);
            let table = held.table.as_deref().zip(write.table.as_deref());
            let other_table = table.is_some_and(|(left, right)| !same_table(left, right));
            let same_key = held.table.is_none()
                || share_key(&held.key, &write.key)
                || share_key(&held.key, &read.key)
                || other_table
                    && held
                        .key
                        .iter()
                        .any(|(_, value)| write.key.iter().any(|(_, key)| key.same(value)));
            same_tx && same_key && (after_read || row >= held.after)
        })
    }

    fn is_claimed(&self, write: &Write) -> bool {
        self.claimed.iter().any(|claim| {
            let table = claim.table.as_deref().zip(write.table.as_deref());
            let other_table = table.is_some_and(|(left, right)| !same_table(left, right));
            share_key(&claim.key, &write.key)
                || other_table
                    && claim
                        .key
                        .iter()
                        .any(|(_, value)| write.key.iter().any(|(_, key)| key.same(value)))
        })
    }

    /// The condition notices that the other request was faster.
    fn is_guarded(&self, row: usize, write: &Write) -> bool {
        let owners = self.owners(row);
        let looked_up = &self.rows[row].key;
        write.key.iter().any(|(column, value)| {
            let is_key = plain(column) == "id" || looked_up.iter().any(|(known, _)| known == column);
            let compares_old = !is_key
                && self
                    .parts(value)
                    .is_some_and(|old| old.parts.iter().any(|part| owners.contains(&part.row)));
            let leaves_state = write.data.iter().any(|set| {
                let summed = self
                    .parts(&set.value)
                    .is_some_and(|new| new.parts.iter().any(|part| part.summed));
                moves_state(column, value, &set.name, &set.value, summed)
            });
            compares_old || leaves_state
        })
    }

    /// `Some` when the version of the row does not stop the second write.
    fn past_version(&self, row: usize, write: &Write) -> Option<Reason> {
        let read = &self.rows[row];
        let root = *self.owners(row).last().expect("row");
        let Some(table) = &self.rows[root].table else {
            return Some(None);
        };
        match table.version {
            Version::None => {
                let replaces = write.via == Via::Save && read.client.library == Library::Mongoose;
                let replaced = self.owners(row).iter().any(|owner| self.rows[*owner].replaced_list);
                (!(replaces && replaced)).then_some(None)
            }
            Version::TypeOrm => self.holds("typeorm/save-ignores-version-column").then(|| {
                if read.optimistic {
                    told("The optimistic lock compares the version only while reading.")
                } else {
                    told("TypeORM counts `@VersionColumn` up but does not compare it.")
                }
            }),
            Version::Sequelize => {
                let past = write.via == Via::ModelUpdate && self.holds("sequelize/model-update-ignores-version");
                past.then(|| Some(format!("`{}.update` does not compare the version.", write.owner)))
            }
            Version::Mikro => (write.via != Via::Save).then_some(None),
            Version::MongooseCompared if write.via == Via::Save => self
                .holds("mongoose/ignores-optimistic-concurrency")
                .then(|| told("Mongoose ignores `optimisticConcurrency` before version 5.10.")),
            Version::MongooseCompared => Some(told("`optimisticConcurrency` compares the version only in `save`.")),
            Version::MongooseList => None,
        }
    }

    /// `Some` when the transaction, or the lack of one, lets the second write through.
    fn past_transaction(&self, row: usize, write: &Write, database: Database) -> Option<Reason> {
        let Some(tx) = write.tx else {
            return Some(None);
        };
        let level = self.transactions[tx].level;
        if level == Level::Unseen {
            return None;
        }
        if self.rows[row].tx != Some(tx) {
            return Some(match (write.client.library, level) {
                (Library::Mongoose | Library::Mongo, _) => {
                    told("The number was read outside the session of the transaction.")
                }
                (_, Level::Default) => None,
                _ => {
                    told("The number was read before the transaction began, so its isolation level does not cover it.")
                }
            });
        }
        match database {
            Database::Postgres if !matches!(level, Level::Repeatable | Level::Serializable) => Some(told(
                "At its default isolation level, a PostgreSQL transaction does not prevent this.",
            )),
            Database::MySql if level != Level::Serializable => {
                Some(told("On MySQL, `REPEATABLE READ` does not prevent this."))
            }
            _ => None,
        }
    }

    pub fn unprotected(&mut self, row: usize, write: &Write) -> Option<Reason> {
        let database = self.project.settings.database(write.client.database);
        let read = &self.rows[row];
        if database == Database::Local
            || write.table.as_deref().is_some_and(is_queue)
            || read.fresh
            || self.locked > 0
            || read.from_props && write.client.library != Library::Supabase
            || self.is_claimed(write)
            || self.is_held(&self.held, row, write, false)
            || self.is_guarded(row, write)
        {
            return None;
        }
        let lock = read.lock;
        let lock_ends = match lock {
            Lock::Read(Some(tx)) if write.tx == Some(tx) => return None,
            Lock::Read(None) if read.client.library == Library::TypeOrm => return None,
            Lock::Read(None) => true,
            _ => false,
        };
        let version = self.past_version(row, write)?;
        let transaction = self.past_transaction(row, write, database)?;
        let locked_late = self.is_held(&self.held, row, write, true);
        let limit = write.limits.first();
        let reason = if locked_late {
            told("The row is locked only after the number was read.")
        } else if lock_ends {
            told("The row lock ends with its own query, because it is not in a transaction.")
        } else {
            version.or(transaction).or_else(|| {
                limit.map(|column| {
                    format!("The condition on `{column}` does not compare it with the number that was read.")
                })
            })
        };
        Some(reason)
    }
}
