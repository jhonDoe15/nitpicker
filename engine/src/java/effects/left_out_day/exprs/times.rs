use super::{Expr, Exprs, Id};

const LAST_DAYS: &[&str] = &["lastDayOfMonth", "lastDayOfYear"];
const LENGTHS: &[(&str, &str)] = &[
    ("withDayOfMonth", "lengthOfMonth"),
    ("atDay", "lengthOfMonth"),
    ("withDayOfYear", "lengthOfYear"),
];

impl Exprs {
    fn is_step(&self, id: Id, names: &[&str]) -> bool {
        matches!(self.get(id), Expr::Step { name, .. } if names.contains(&&*name))
    }

    fn is_int(&self, id: Id, number: i64) -> bool {
        self.get(id) == Expr::Int(number)
    }

    fn is_december(&self, id: Id) -> bool {
        self.is_int(id, 12) || matches!(self.get(id), Expr::Constant(name) if name.ends_with("Month.DECEMBER"))
    }

    pub(super) fn last_day(&self, name: &str, of: &[Id]) -> Option<Id> {
        let last = match (name, of) {
            ("atEndOfMonth", [month]) => *month,
            ("with", [day, adjuster]) if self.is_step(*adjuster, LAST_DAYS) => *day,
            ("of", [year, month, day]) if self.is_int(*day, 31) && self.is_december(*month) => *year,
            ("of", [year, _, day]) if self.is_step(*day, &["lengthOfMonth"]) => *year,
            (_, [day, length])
                if LENGTHS
                    .iter()
                    .any(|(set, of)| name == *set && self.is_step(*length, &[of])) =>
            {
                *day
            }
            _ => return None,
        };
        Some(self.add(Expr::LastDay(last)))
    }

    pub fn ends_the_period_from(&self, day: Id, start: Id) -> bool {
        let Expr::Step { name, of } = self.get(day) else {
            return false;
        };
        let [next, one] = of[..] else { return false };
        let Expr::Step { name: longer, of: from } = self.get(next) else {
            return false;
        };
        &*name == "minusDays"
            && self.is_int(one, 1)
            && ["plusMonths", "plusYears"].contains(&&*longer)
            && from.first() == Some(&start)
    }

    pub fn moved(&self, id: Id) -> Option<Id> {
        let Expr::Step { name, of } = self.get(id) else {
            return None;
        };
        (name.starts_with("plus") || name.starts_with("minus")).then(|| of.first().copied())?
    }
}

#[cfg(test)]
mod tests {
    use super::super::UNKNOWN;
    use super::*;

    #[test]
    fn last_days_of_months_and_years() {
        let exprs = Exprs::default();
        let day = exprs.add(Expr::Parameter(1));
        let int = |number| exprs.add(Expr::Int(number));
        let length = exprs.step("lengthOfMonth", &[day]);
        let adjuster = exprs.step("lastDayOfMonth", &[]);
        let last = |id| matches!(exprs.get(id), Expr::LastDay(_));
        assert!(last(exprs.step("atEndOfMonth", &[day])));
        assert!(last(exprs.step("withDayOfMonth", &[day, length])));
        assert!(last(exprs.step("with", &[day, adjuster])));
        assert!(last(exprs.step("of", &[day, int(12), int(31)])));
        assert!(!last(exprs.step("of", &[day, int(1), int(31)])));
        assert!(!last(exprs.step("withDayOfMonth", &[day, int(1)])));
    }

    #[test]
    fn the_day_before_the_next_period() {
        let exprs = Exprs::default();
        let start = exprs.add(Expr::Parameter(1));
        let one = exprs.add(Expr::Int(1));
        let next = exprs.step("plusMonths", &[start, one]);
        let end = exprs.step("minusDays", &[next, one]);
        assert!(exprs.ends_the_period_from(end, start));
        assert!(!exprs.ends_the_period_from(next, start) && !exprs.ends_the_period_from(end, UNKNOWN));
    }
}
