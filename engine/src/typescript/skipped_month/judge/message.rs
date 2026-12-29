use super::Use;
use crate::typescript::skipped_month::place::Place;
use crate::typescript::skipped_month::start::Dates;
use crate::typescript::skipped_month::step::{Form, Step};
use oxc_span::Span;

struct Said<'n, 'b> {
    dates: &'n Dates<'n, 'b>,
    step: &'n Step<'b>,
}

impl<'b> Said<'_, 'b> {
    fn text(&self, span: Span) -> &'b str {
        self.dates.nodes.text(span)
    }

    fn base(&self) -> Option<&'b str> {
        let named = self.step.place(self.dates).filter(|place: &Place| place.path.len() < 3);
        named.map(|_| self.text(oxc_span::GetSpan::span(self.step.base)))
    }

    fn set(&self) -> &'static str {
        if self.step.utc { "setUTCDate" } else { "setDate" }
    }

    fn get(&self) -> &'static str {
        if self.step.utc { "getUTCDate" } else { "getDate" }
    }

    fn why(&self) -> &'static str {
        if self.step.back {
            "one month before 31 March becomes 3 March, because February has no 31st"
        } else {
            "one month after 31 January becomes 3 March, because February has no 31st"
        }
    }

    fn day_first(&self, day: &str) -> String {
        match (&self.step.form, self.base()) {
            (Form::Made { day: own } | Form::Set { own_day: Some(own), .. }, _) => {
                format!("Write `{day}` instead of `{}`.", self.text(*own))
            }
            (_, Some(base)) => format!("Call `{base}.{}({day})` before it.", self.set()),
            _ => format!("Set the day to {day} before it."),
        }
    }

    fn both(&self, set: Span) -> String {
        match (&self.step.form, self.base()) {
            (Form::Set { month, own_day: None }, Some(base)) => {
                let name = if self.step.utc { "setUTCMonth" } else { "setMonth" };
                format!("Write `{base}.{name}({}, 0)` instead of both.", self.text(*month))
            }
            _ => format!("{} Then `{}` is not needed.", self.day_first("0"), self.text(set)),
        }
    }

    fn capped(&self, repeated: bool) -> String {
        let set = self.set();
        match (&self.step.form, self.base()) {
            (Form::Set { .. }, Some(_)) if repeated => format!(
                "Count every date from the first one, and go back to the last day of the month with `{set}(0)` when \
                 its day has changed."
            ),
            (Form::Set { .. }, Some(base)) => format!(
                "Keep the day before it, `const day = {base}.{get}()`, and go back to the last day of the month after \
                 it: `if ({base}.{get}() !== day) {base}.{set}(0)`.",
                get = self.get(),
            ),
            _ => format!(
                "Keep the date in a variable, and go back to the last day of the month with `{set}(0)` when its day \
                 has changed."
            ),
        }
    }
}

pub fn message<'b>(dates: &Dates<'_, 'b>, step: &Step<'b>, found: &Use) -> String {
    let said = Said { dates, step };
    let (written, why) = (said.text(step.span), said.why());
    match found {
        Use::Read => {
            let fix = said.day_first("1");
            format!("`{written}` gives the wrong month at the end of a month: {why}. {fix}")
        }
        Use::Late(set) => {
            let (set, fix) = (said.text(*set), said.day_first("1"));
            format!("`{written}` skips a month at the end of a month: {why}, and `{set}` comes too late. {fix}")
        }
        Use::MonthEnd(set) => {
            let fix = said.both(*set);
            let set = said.text(*set);
            format!(
                "`{written}` gives the wrong month at the end of a month: {why}, so `{set}` ends in the wrong month. \
                 {fix}"
            )
        }
        Use::Due { repeated } => {
            format!(
                "`{written}` goes past the end of a shorter month: {why}. {}",
                said.capped(*repeated)
            )
        }
    }
}
