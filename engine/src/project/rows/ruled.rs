//! The findings of the rules on facts, as `ruleFindingFactory` makes them: one that an exception names is left out,
//! one whose identity came up before is numbered, and the message ends with the exception to add.
use super::{Classification, Row};
use crate::project::exceptions::Exceptions;
use crate::project::exceptions::sentence::Entry;
use crate::project::identity::Occurrences;

pub struct RuleRows<'e, ReportOnly> {
    exceptions: &'e Exceptions,
    is_report_only: ReportOnly,
    occurrences: Occurrences,
}

impl<'e, ReportOnly: Fn(&str) -> bool> RuleRows<'e, ReportOnly> {
    pub fn new(exceptions: &'e Exceptions, is_report_only: ReportOnly) -> RuleRows<'e, ReportOnly> {
        RuleRows {
            exceptions,
            is_report_only,
            occurrences: Occurrences::default(),
        }
    }

    /// The finding, `None` when an exception names its rule and path.
    pub fn row(&mut self, row: Row) -> Option<Row> {
        if self.exceptions.excepts(&row.rule, &[&row.path]) {
            return None;
        }
        let count = self
            .occurrences
            .next(&format!("{}\0{}\0{}", row.rule, row.path, row.identity));
        Some(self.numbered(row, count))
    }

    /// `row` for a finding whose place among those of the same identity the rule counted itself.
    pub fn counted(&self, row: Row, count: usize) -> Option<Row> {
        (!self.exceptions.excepts(&row.rule, &[&row.path])).then(|| self.numbered(row, count))
    }

    fn numbered(&self, mut row: Row, count: usize) -> Row {
        if count != 1 {
            row.identity = format!("{}#{count}", row.identity);
        }
        let offered = Entry {
            rule: &row.rule,
            path: &row.path,
            ..Entry::default()
        };
        row.message = format!("{} {}", row.message, offered.sentence());
        if (self.is_report_only)(&row.rule) {
            row.classification = Classification::Descriptive;
        }
        row
    }
}
