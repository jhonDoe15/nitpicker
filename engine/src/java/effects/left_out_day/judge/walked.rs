use super::super::eval::Eval;
use super::super::exprs::{Expr, Id};
use super::super::queries::compared::loop_around;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use std::rc::Rc;

const DAY: &str = "java/time/LocalDate";
const COMPARISONS: &[&str] = &["equals", "isEqual", "isBefore", "isAfter", "compareTo"];

fn steps(flow: &MethodFlow, index: usize, operand: usize) -> bool {
    let from = Origins::new(flow)
        .identity(flow.operands(index).get(operand).copied())
        .terminals;
    loop_around(flow, index).is_some()
        && from
            .items()
            .iter()
            .any(|at| flow.calls_one_of(*at as usize, &["plusDays", "plus"]))
}

fn only_compared(flow: &MethodFlow, day: usize) -> bool {
    (0..flow.len())
        .filter(|at| flow.calls_one_of(*at, COMPARISONS))
        .any(|at| {
            let of = flow.operands(at);
            of.iter().any(|one| one.contains(&(day as u32))) && !(0..of.len()).any(|operand| steps(flow, at, operand))
        })
}

pub fn stops_before(eval: &Eval, flow: &Rc<MethodFlow>, ends: &[Id]) -> bool {
    if ends.is_empty() {
        return false;
    }
    let is_end = |id: Id| eval.exprs.ways(id).iter().any(|way| ends.contains(way));
    let calls = |names: &'static [&'static str]| {
        let named = (0..flow.len()).filter(move |at| flow.calls_one_of(*at, names));
        let of_a_day = named.filter(|at| flow.call(*at).is_some_and(|call| &*call.owner == DAY));
        of_a_day.map(|at| (at, eval.operands(flow, at)))
    };
    let loops = |before: &str, after: &str| {
        calls(&["isBefore", "isAfter"]).any(|(at, of)| {
            let name = flow.call(at).map_or("", |call| &*call.name);
            let [left, right] = of[..] else { return false };
            name == before && is_end(right) && steps(flow, at, 0) || name == after && is_end(left) && steps(flow, at, 1)
        })
    };
    let meets = calls(&["isEqual", "equals"]).any(|(at, of)| {
        let [left, right] = of[..] else { return false };
        is_end(right) && steps(flow, at, 0) || is_end(left) && steps(flow, at, 1)
    });
    let the_day_before = calls(&["minusDays"]).any(|(at, of)| {
        let one = matches!(of[..], [day, days] if is_end(day) && eval.exprs.get(days) == Expr::Int(1));
        one && !only_compared(flow, at)
    });
    let listed = calls(&["datesUntil"]).any(|(_, of)| of.get(1).is_some_and(|end| is_end(*end)));
    the_day_before || listed || loops("isBefore", "isAfter") && !loops("isAfter", "isBefore") && !meets
}
