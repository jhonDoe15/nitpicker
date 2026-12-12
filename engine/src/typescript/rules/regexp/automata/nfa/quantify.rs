//! `baseQuantify` of refa's NFA and what it builds on: repeating a sub graph and making it `A+`.
use super::ops::{append_graph, copy, make_empty};
use super::{Factory, Graph, Nfa, State};
use crate::typescript::rules::regexp::automata::Fail;

/// `baseRepeat`.
fn repeat(graph: &mut Graph, factory: &mut Factory, base: &mut Nfa, times: f64) -> Result<(), Fail> {
    if times == 0.0 {
        make_empty(graph, base);
        base.finals.push(base.initial);
        return Ok(());
    }
    if times == 1.0 || (base.finals.len() == 1 && base.is_final(base.initial)) || base.finals.is_empty() {
        return Ok(());
    }
    let keeps_initial = base.is_final(base.initial);
    let mut real = base.finals.clone();
    base.delete_final(base.initial);
    if !keeps_initial {
        real.clear();
    }
    let template = copy(graph, factory, base)?;
    let mut left = times;
    while left > 2.0 {
        let next = copy(graph, factory, &template)?;
        append_graph(graph, base, &next);
        collect(&mut real, &base.finals, keeps_initial);
        left -= 1.0;
    }
    append_graph(graph, base, &template);
    if keeps_initial {
        collect(&mut real, &base.finals, true);
        base.finals = real;
    }
    Ok(())
}

fn collect(real: &mut Vec<State>, finals: &[State], keep: bool) {
    if keep {
        for last in finals {
            if !real.contains(last) {
                real.push(*last);
            }
        }
    }
}

/// `basePlus`.
fn plus(graph: &mut Graph, base: &Nfa) {
    let edges = graph.nodes[base.initial].out.0.clone();
    for last in &base.finals {
        if *last != base.initial {
            for (to, via) in &edges {
                graph.link(*last, *to, via);
            }
        }
    }
}

/// `baseIsPlusExpression`.
fn is_plus(graph: &Graph, base: &Nfa) -> bool {
    let initial = &graph.nodes[base.initial].out;
    base.finals.iter().filter(|last| **last != base.initial).all(|last| {
        let out = &graph.nodes[*last].out;
        out.len() == initial.len() && out.0.iter().all(|(to, _)| initial.has(*to))
    })
}

/// `baseQuantify`.
pub fn quantify(graph: &mut Graph, factory: &mut Factory, base: &mut Nfa, min: f64, max: f64) -> Result<(), Fail> {
    if max == 0.0 {
        make_empty(graph, base);
        base.finals.push(base.initial);
        return Ok(());
    }
    let mut min = min;
    if base.is_final(base.initial) {
        min = 0.0;
    } else if min == 0.0 {
        base.finals.push(base.initial);
    }
    if max == 1.0 {
        return Ok(());
    }
    if is_plus(graph, base) {
        if min <= 1.0 {
            return Ok(());
        }
        let one_or_more = copy(graph, factory, base)?;
        for last in base.finals.clone() {
            for to in graph.nodes[last].out.keys() {
                graph.unlink(last, to);
            }
        }
        repeat(graph, factory, base, min - 1.0)?;
        append_graph(graph, base, &one_or_more);
        return Ok(());
    }
    if min == max {
        repeat(graph, factory, base, min)
    } else if max.is_finite() {
        let mut optional = copy(graph, factory, base)?;
        optional.add_final(optional.initial);
        repeat(graph, factory, &mut optional, max - min)?;
        repeat(graph, factory, base, min)?;
        append_graph(graph, base, &optional);
        Ok(())
    } else if min > 1.0 {
        let tail = copy(graph, factory, base)?;
        plus(graph, &tail);
        repeat(graph, factory, base, min - 1.0)?;
        append_graph(graph, base, &tail);
        Ok(())
    } else {
        plus(graph, base);
        Ok(())
    }
}
