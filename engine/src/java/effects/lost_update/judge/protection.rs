use super::super::data::Library;
use super::super::data::entities::Versioning;
use super::super::values::Value;
use super::super::walk::Walk;
use super::{Reason, Target};

impl Walk<'_> {
    pub(super) fn lost(&self, target: &Target, number: usize, source: &Value) -> Option<Reason> {
        let read = &self.reads[number];
        if read.hidden || read.locked && !self.of_a_shared_row(source) || self.guarded() {
            return None;
        }
        let same = read.transaction.is_some() && read.transaction == self.context.transaction;
        let version = self.version(target, same)?;
        let transaction = self.level_reason(read.transaction, target.library)?;
        let limit = target
            .query
            .is_some_and(|query| query.limited)
            .then_some(Reason::LimitOnly);
        let late = (read.late || self.locked_later(number)).then_some(Reason::LateLock);
        let unlocked = read.lock_without_transaction.then_some(Reason::LockWithoutTransaction);
        let ignored = || read.ignored.clone().filter(|reason| self.would_help(reason));
        Some(
            version
                .or(limit)
                .or(late)
                .or(unlocked)
                .or_else(ignored)
                .unwrap_or(transaction),
        )
    }

    fn version(&self, target: &Target, same: bool) -> Option<Option<Reason>> {
        let Some(entity) = target.entity else { return Some(None) };
        let versioning = self.world.tables.versioning(entity, target.field, target.library);
        if versioning == Versioning::None {
            return Some(None);
        }
        if target.query.is_some() {
            let skipped = matches!(versioning, Versioning::Compared | Versioning::ColumnLeftOut);
            return (skipped && target.library == Library::Jpa).then_some(Some(Reason::QueryIgnoresVersion));
        }
        match versioning {
            Versioning::ColumnLeftOut => Some(Some(Reason::ColumnIgnoresVersion)),
            Versioning::ComparedInTransaction if !same => Some(Some(Reason::ReadAgainOnSave)),
            _ => None,
        }
    }

    fn level_reason(&self, read_in: Option<usize>, library: Library) -> Option<Reason> {
        let now = self.context.transaction;
        if library == Library::Mongo {
            return (read_in.is_none() && now.is_none()).then_some(Reason::None);
        }
        let Some(number) = read_in.filter(|number| self.transactions[*number].open) else {
            return Some(Reason::None);
        };
        let transaction = &self.transactions[number];
        if now != Some(number) || transaction.read_only {
            return None;
        }
        let (database, level) = self.world.settings.losing(transaction.level)?;
        Some(level.map_or(Reason::DefaultLevel(database), |level| Reason::Level(level, database)))
    }

    fn would_help(&self, reason: &Reason) -> bool {
        match reason {
            Reason::OwnCall(level) | Reason::Joined(level, _) => {
                level.is_strict() && self.world.settings.losing(*level).is_none()
            }
            _ => false,
        }
    }

    fn locked_later(&self, number: usize) -> bool {
        let read = &self.reads[number];
        self.holds.iter().any(|hold| {
            let after = hold.locks && hold.after > number && hold.transaction == read.transaction;
            after && (hold.row == Some(number) || self.same_row(number, read.entity.as_deref(), &hold.keys))
        })
    }

    fn of_a_shared_row(&self, source: &Value) -> bool {
        let Value::Field(object, _) = source else { return false };
        let mut object = &**object;
        loop {
            object = match object {
                Value::Item(inner, _) => inner,
                Value::Field(inner, name) => {
                    let owner = self.entity_of(inner);
                    let relation = owner.and_then(|owner| self.world.tables.relation(&owner, name));
                    if relation.is_none_or(|relation| relation.shared) {
                        return true;
                    }
                    inner
                }
                _ => return false,
            };
        }
    }
}
