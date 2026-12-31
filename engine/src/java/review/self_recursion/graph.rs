//! Which methods reach which over the calls of a file.

/// A step from one method to another, both by their place among the methods of the file.
pub trait Edge {
    fn ends(&self) -> (usize, usize);
}

impl<E: Edge> Edge for &E {
    fn ends(&self) -> (usize, usize) {
        (*self).ends()
    }
}

/// The methods reached from `start`, itself first.
pub fn reachable<E: Edge>(start: usize, edges: &[E]) -> Vec<usize> {
    let mut seen = vec![start];
    let mut next = 0;
    while next < seen.len() {
        let current = seen[next];
        for (source, target) in edges.iter().map(Edge::ends) {
            if source == current && !seen.contains(&target) {
                seen.push(target);
            }
        }
        next += 1;
    }
    seen
}

fn closes_cycle<E: Edge>(edge: &E, edges: &[E]) -> bool {
    let (source, target) = edge.ends();
    reachable(target, edges).contains(&source)
}

pub fn has_cycle<E: Edge>(edges: &[E]) -> bool {
    edges.iter().any(|edge| closes_cycle(edge, edges))
}

/// The places of the edges of each cycle; cycles that share a method are one.
pub fn cycles<E: Edge>(edges: &[E]) -> Vec<Vec<usize>> {
    let mut found: Vec<(usize, Vec<usize>)> = Vec::new();
    for (place, edge) in edges.iter().enumerate() {
        if !closes_cycle(edge, edges) {
            continue;
        }
        let (source, _) = edge.ends();
        let reached = reachable(source, edges);
        let known = found
            .iter_mut()
            .find(|(member, _)| reached.contains(member) && reachable(*member, edges).contains(&source));
        match known {
            Some((_, cycle)) => cycle.push(place),
            None => found.push((source, vec![place])),
        }
    }
    found.into_iter().map(|(_, cycle)| cycle).collect()
}
