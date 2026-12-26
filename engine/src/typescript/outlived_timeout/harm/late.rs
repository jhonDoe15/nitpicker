//! Writes that are right to be there, also when they happen twice.
use crate::typescript::outlived_timeout::known::callee::Callee;
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use oxc_ast::AstKind;
use regex::Regex;
use std::sync::LazyLock;

/// A row of a table that only notes what happened.
pub fn is_noted(call: At) -> bool {
    static NOTES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i:\baudits?\b|audit_?(?:log|trail|event|entr)|_logs?\b|\blogs?\b)|[a-z]Logs?\b")
            .expect("pattern")
    });
    static HOURS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:work|time|hour)_?logs?\b").expect("pattern"));
    let table = call
        .argument(0)
        .filter(|table| matches!(call.called(), "insert") && table.is_name());
    let places = [call.callee(), table];
    places
        .into_iter()
        .flatten()
        .any(|place| NOTES.is_match(place.text()) && !HOURS.is_match(place.text()))
}

impl<'w> World<'w> {
    /// `if (!existing) await table.insert(row)`: the same table was asked first, and a test on the answer decides.
    pub fn is_looked_up(&self, call: At<'w>) -> bool {
        if call.called().starts_with("update") {
            return false;
        }
        let (Some(table), Some(function)) = (table_of(call), call.function()) else {
            return false;
        };
        let is_known = |test: At<'w>| {
            test.names()
                .into_iter()
                .any(|name| self.is_read_from(name.declaration(), &table))
        };
        let is_chosen = call
            .ancestors()
            .take_while(|above| *above != function)
            .any(|above| match above.kind() {
                AstKind::LogicalExpression(it) => above.to(&it.right).holds(call) && is_known(above.to(&it.left)),
                AstKind::ConditionalExpression(it) => is_known(above.to(&it.test)),
                _ => false,
            });
        let mut before = function.own().filter(|at| at.span().start < call.span().start);
        is_chosen
            || before.any(|at| {
                let AstKind::IfStatement(it) = at.kind() else {
                    return false;
                };
                let test = at.to(&it.test);
                let is_made_when_missing = match (at.to(&it.consequent).holds(call), at.holds(call)) {
                    (true, _) => is_about_presence(test, false),
                    (_, true) => is_about_presence(test, true),
                    _ => is_about_presence(test, true) && !self.exits(at.to(&it.consequent), None, None).falls,
                };
                is_made_when_missing && is_known(test)
            })
    }

    fn is_read_from(&self, declared: At<'w>, table: &str) -> bool {
        let AstKind::VariableDeclarator(it) = declared.kind() else {
            return false;
        };
        let Some(init) = it.init.as_ref().map(|init| declared.to(init).bare()) else {
            return false;
        };
        if !matches!(init.kind(), AstKind::AwaitExpression(_)) {
            return false;
        }
        init.text().contains(table)
            || matches!(self.callee(init.awaited()), Callee::Own(function) if function.text().contains(table))
    }
}

/// `if (existing)` and `if (rows.length > 0)`, or `if (!existing)` and `if (existing === null)`.
fn is_about_presence(test: At, is_there: bool) -> bool {
    static THERE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:!!)?\w+(?:\??\.\w+|\[0\])*(?:\s*(?:>|!==?)\s*(?:0|null|undefined))?$").expect("pattern")
    });
    static MISSING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:!\w+(?:\??\.\w+|\[0\])*|\w+(?:\??\.\w+)*\s*===?\s*(?:0|null|undefined))$").expect("pattern")
    });
    let wanted = if is_there { &THERE } else { &MISSING };
    test.text().split("&&").any(|part| wanted.is_match(part.trim()))
}

/// What names the table of an insert: `from('orders')`, `prisma.order.` or the first argument of `insert(orders)`.
fn table_of(call: At) -> Option<String> {
    static NAMED: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"from\(\s*(['"`][\w.]+['"`])\s*\)"#).expect("pattern"));
    let (object, method) = call.callee()?.member()?;
    if let Some(found) = NAMED.captures(object.text()) {
        return Some(found[1].to_string());
    }
    if let Some(table) = call.argument(0).filter(|table| method == "insert" && table.is_name()) {
        return Some(table.text().to_string());
    }
    let (_, model) = object.member()?;
    Some(format!(".{model}."))
}
