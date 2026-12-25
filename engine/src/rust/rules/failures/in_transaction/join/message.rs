use super::super::facts::{Place, Transaction};
use crate::rust::rules::failures::as_empty::facts::join::shown;

#[derive(Clone, Debug)]
pub enum Lost {
    At(Place),
    OtherPasses,
}

pub fn message(transaction: &Transaction, commit: &Place, lost: &Lost, at: &Place, is_in_a_helper: bool) -> String {
    let line = commit.line;
    let place = if is_in_a_helper {
        format!(
            "in `{}` (line {line} of `{}`)",
            transaction.function,
            shown(&commit.file)
        )
    } else {
        format!("on line {line}")
    };
    let (who, writes) = match &transaction.name {
        Some(name) => (format!("`{name}.commit()`"), format!("the writes in `{name}`")),
        None => ("the transaction".to_string(), "the writes in it".to_string()),
    };
    let included = match lost {
        Lost::OtherPasses => "those of the other passes".to_string(),
        Lost::At(write) if write.file == at.file && write.file == commit.file => {
            format!("the one on line {}", write.line)
        }
        Lost::At(write) => format!("the one on line {} of `{}`", write.line, shown(&write.file)),
    };
    format!(
        "When this fails, PostgreSQL cancels the whole transaction, but the failure is dropped here and {who} {place} \
         still answers `Ok`: {writes} are lost, {included} included. Pass the failure on, or run this in a savepoint \
         (`{}`).",
        transaction.savepoint
    )
}
