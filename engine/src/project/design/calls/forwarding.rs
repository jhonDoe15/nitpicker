//! `forwarding-chain`: hops that only pass their parameters on.
use crate::project::design::facts::{Callable, Forward};
use crate::project::design::index::Index;
use crate::project::rows::Row;
use rustc_hash::FxHashSet;

pub const RULE: &str = "forwarding-chain";
const LEAST_HOPS: usize = 2;
const MOST_HOPS: usize = 10;

fn is_typed(kind: &str) -> bool {
    !matches!(kind, "any" | "unknown" | "Any")
}

/// The call of a body that hands all parameters on in their order and does nothing else.
pub fn plain_forward(callable: &Callable) -> Option<&Forward> {
    let forward = callable.forward.as_ref().filter(|_| !callable.entry)?;
    let in_order = forward.arguments.iter().copied().eq(0..callable.params.len() as i64);
    let is_plain = (callable.params.iter()).all(|param| !(param.variadic || param.optional || param.pattern));
    (in_order && is_plain).then_some(forward)
}

/// Whether two callables take the same typed parameters and answer the same.
pub fn same_contract(from: &Callable, returned: bool, to: &Callable) -> bool {
    let same_params = from.params.len() == to.params.len()
        && (from.params.iter().zip(&to.params))
            .all(|(own, other)| own.kind.as_deref().is_some_and(is_typed) && own.kind == other.kind);
    let same_answer = from.returns == to.returns
        && from
            .returns
            .as_deref()
            .is_none_or(|returns| is_typed(returns) && returned);
    same_params && same_answer
}

fn next<'f>(callable: &Callable, index: &Index<'f>) -> Option<&'f Callable> {
    let forward = plain_forward(callable)?;
    let target = index.find_callable(&forward.target)?;
    let can_hop = (target.exported || !callable.exported)
        && !target.entry
        && target.file != callable.file
        && index.is_production(&target.file);
    (can_hop && same_contract(callable, forward.returned, target)).then_some(target)
}

fn chain<'f>(head: &'f Callable, index: &Index<'f>) -> Vec<&'f Callable> {
    let mut chain = vec![head];
    while chain.len() <= MOST_HOPS
        && let Some(target) = next(chain[chain.len() - 1], index)
        && chain.iter().all(|seen| seen.id != target.id)
    {
        chain.push(target);
    }
    chain
}

fn row(chain: &[&Callable], index: &Index) -> Row {
    let (head, last) = (chain[0], chain[chain.len() - 1]);
    let path: Vec<String> = (chain.iter())
        .map(|callable| format!("{} ({})", index.name(callable), callable.file))
        .collect();
    let modules: FxHashSet<&str> = chain.iter().map(|callable| callable.file.as_str()).collect();
    let ids: Vec<&str> = chain.iter().map(|callable| callable.id.as_str()).collect();
    let name = index.name(head);
    let message = format!(
        "{} pass the same parameters in order and return the result unchanged, across {} modules. Call {} directly \
         where {name} is used, or let a hop own something (a type change, a policy, a dependency) so it hides more \
         than it forwards.",
        path.join(" -> "),
        modules.len(),
        index.name(last),
    );
    Row::enforceable(RULE, &head.file, ids.join(">"), message)
        .symbol(name)
        .line(head.line)
}

pub fn chains(index: &Index) -> Vec<Row> {
    let targets: FxHashSet<&str> = (index.callables.iter())
        .filter_map(|callable| Some(next(callable, index)?.id.as_str()))
        .collect();
    (index.callables.iter())
        .filter(|callable| !targets.contains(callable.id.as_str()) && !index.is_published(callable))
        .map(|head| chain(head, index))
        .filter(|chain| chain.len() > LEAST_HOPS)
        .map(|chain| row(&chain, index))
        .collect()
}
