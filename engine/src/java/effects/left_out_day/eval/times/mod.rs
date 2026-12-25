pub mod changed;

use super::super::exprs::{Expr, Id, NOTHING, NOW, Place, TODAY, UNKNOWN};
use super::Eval;
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use std::rc::Rc;

const DATES: &[&str] = &["java/util/Date", "java/sql/Timestamp"];
const CONVERSIONS: &[&str] = &[
    "toInstant",
    "atZone",
    "atOffset",
    "toLocalDateTime",
    "toOffsetDateTime",
    "toZonedDateTime",
    "withZoneSameInstant",
    "withOffsetSameInstant",
    "atZoneSameInstant",
    "toEpochMilli",
    "toEpochSecond",
    "getTime",
];
const MAKERS: &[&str] = &[
    "ofInstant",
    "ofEpochMilli",
    "ofEpochSecond",
    "from",
    "ofLocal",
    "valueOf",
];
const MIDNIGHTS: &[&str] = &["java/time/LocalTime.MIN", "java/time/LocalTime.MIDNIGHT"];
const WRAPPERS: &[&str] = &[
    "java/util/Objects",
    "java/util/Optional",
    "org/springframework/util/ObjectUtils",
    "org/apache/commons/lang3/ObjectUtils",
    "java/lang/Long",
];

impl Eval<'_> {
    pub(super) fn time_call(&self, member: &Member, of: &[Id], place: Place) -> Option<Id> {
        let (owner, name) = (&*member.owner, &*member.name);
        if WRAPPERS.contains(&owner) {
            return self.wrapped(name, of);
        }
        if owner == "java/lang/System" && name == "currentTimeMillis" {
            return Some(NOW);
        }
        if !owner.starts_with("java/time/") && !DATES.contains(&owner) {
            return None;
        }
        let day = descriptor::arguments(&member.desc).first() == Some(&"Ljava/time/LocalDate;");
        Some(match name {
            "now" if owner == "java/time/LocalDate" => TODAY,
            "now" | "instant" | "millis" => NOW,
            "parse" => self.exprs.step("parse", of),
            "atStartOfDay" => self.midnight(of[0], place),
            "atTime" if self.at_midnight(of.get(1..).unwrap_or_default()) => self.midnight(of[0], place),
            "of" if day && of.get(1).is_some_and(|time| self.at_midnight(&[*time])) => self.midnight(of[0], place),
            "of" if owner == "java/time/ZonedDateTime" && of.len() == 2 => of[0],
            "with" if of.len() == 2 && self.at_midnight(&of[1..]) => self.cut(of[0], place),
            "truncatedTo" if self.is_days(of.get(1).copied()) => self.cut(of[0], place),
            "truncatedTo" => of[0],
            "toLocalDate" => self.day_of(of[0]),
            _ if CONVERSIONS.contains(&name) => *of.first()?,
            _ if MAKERS.contains(&name) && owner != "java/time/LocalDate" => self.made_from(member, of),
            _ => self.exprs.step(name, of),
        })
    }

    fn made_from(&self, member: &Member, of: &[Id]) -> Id {
        let text = member.desc.starts_with("(Ljava/lang/String;)");
        if text {
            self.exprs.step("parse", of)
        } else {
            of.first().copied().unwrap_or(UNKNOWN)
        }
    }

    fn midnight(&self, day: Id, place: Place) -> Id {
        self.exprs.add(Expr::Midnight { day, place })
    }

    fn cut(&self, moment: Id, place: Place) -> Id {
        self.midnight(self.day_of(moment), place)
    }

    fn day_of(&self, moment: Id) -> Id {
        match self.exprs.get(moment) {
            Expr::Now => TODAY,
            Expr::Midnight { day, .. } => day,
            _ => self.exprs.step("toLocalDate", &[moment]),
        }
    }

    fn is_days(&self, unit: Option<Id>) -> bool {
        let days = |id| self.exprs.get(id) == Expr::Constant("java/time/temporal/ChronoUnit.DAYS".into());
        unit.is_some_and(days)
    }

    fn at_midnight(&self, time: &[Id]) -> bool {
        let zero = |id: &Id| self.exprs.get(*id) == Expr::Int(0);
        match time {
            [] => false,
            [one] => match self.exprs.get(*one) {
                Expr::Constant(name) => MIDNIGHTS.contains(&&*name),
                Expr::Step { name, of } => &*name == "of" && of.len() > 1 && of.iter().all(zero),
                _ => false,
            },
            _ => time.iter().all(zero),
        }
    }

    fn wrapped(&self, name: &str, of: &[Id]) -> Option<Id> {
        Some(match name {
            "requireNonNull" | "of" | "ofNullable" | "get" | "orElseThrow" | "valueOf" | "longValue" => *of.first()?,
            "empty" => NOTHING,
            "requireNonNullElse" | "defaultIfNull" | "orElse" => {
                self.exprs.any(of.iter().copied().filter(|way| *way != NOTHING))
            }
            _ => return None,
        })
    }

    pub(super) fn object(&self, flow: &Rc<MethodFlow>, index: usize, class: &str) -> Id {
        let place = Place { flow: flow.id, index };
        let other = || self.exprs.add(Expr::Call { place, of: [].into() });
        if !DATES.contains(&class) || self.is_changed_later(flow, index) {
            return other();
        }
        let origins = Origins::new(flow);
        let builds = |at: &usize| {
            flow.call(*at)
                .is_some_and(|call| &*call.name == "<init>" && &*call.owner == class)
                && origins.identity(flow.receiver(*at)).terminals.contains(index as u32)
        };
        let Some(built) = (index + 1..flow.len()).find(builds) else {
            return other();
        };
        match self.operands(flow, built)[..] {
            [_] => NOW,
            [_, moment] => moment,
            _ => other(),
        }
    }
}
