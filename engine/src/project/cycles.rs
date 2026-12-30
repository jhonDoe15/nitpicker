//! Groups of names that all lead to each other.
use super::by_code_units;
use std::collections::HashMap;

struct Search<'g> {
    next: Vec<Vec<usize>>,
    /// When the search came to a node, and the earliest open node it leads back to.
    order: Vec<Option<usize>>,
    low: Vec<usize>,
    open: Vec<bool>,
    stack: Vec<usize>,
    count: usize,
    names: &'g [&'g str],
}

impl<'g> Search<'g> {
    fn enter(&mut self, node: usize) {
        self.order[node] = Some(self.count);
        self.low[node] = self.count;
        self.count += 1;
        self.open[node] = true;
        self.stack.push(node);
    }

    /// The members of the group that the node was the first of.
    fn leave(&mut self, node: usize) -> Option<Vec<&'g str>> {
        if Some(self.low[node]) != self.order[node] {
            return None;
        }
        let first = self.stack.iter().rposition(|open| *open == node)?;
        let members = self.stack.split_off(first);
        for member in &members {
            self.open[*member] = false;
        }
        let mut names: Vec<&str> = members.into_iter().map(|member| self.names[member]).collect();
        names.sort_by(|left, right| by_code_units(left, right));
        (names.len() > 1).then_some(names)
    }

    fn walk(&mut self, start: usize, groups: &mut Vec<Vec<&'g str>>) {
        self.enter(start);
        let mut trail = vec![(start, 0)];
        while let Some((node, at)) = trail.last_mut() {
            let node = *node;
            let Some(target) = self.next[node].get(*at).copied() else {
                trail.pop();
                groups.extend(self.leave(node));
                if let Some((parent, _)) = trail.last() {
                    self.low[*parent] = self.low[*parent].min(self.low[node]);
                }
                continue;
            };
            *at += 1;
            match self.order[target] {
                None => {
                    self.enter(target);
                    trail.push((target, 0));
                }
                Some(order) if self.open[target] => self.low[node] = self.low[node].min(order),
                Some(_) => {}
            }
        }
    }
}

/// The groups of two names and more, each sorted, sorted by their first name. An edge to a name that is not among
/// `names` leads nowhere.
pub fn strongly_connected<'g>(
    names: &'g [&'g str],
    edges: impl IntoIterator<Item = (&'g str, &'g str)>,
) -> Vec<Vec<&'g str>> {
    let places: HashMap<&str, usize> = names.iter().enumerate().map(|(at, name)| (*name, at)).collect();
    let mut next = vec![Vec::new(); names.len()];
    for (source, target) in edges {
        if let (Some(source), Some(target)) = (places.get(source), places.get(target)) {
            next[*source].push(*target);
        }
    }
    let mut search = Search {
        next,
        order: vec![None; names.len()],
        low: vec![0; names.len()],
        open: vec![false; names.len()],
        stack: Vec::new(),
        count: 0,
        names,
    };
    let mut groups = Vec::new();
    for start in 0..names.len() {
        if search.order[start].is_none() {
            search.walk(start, &mut groups);
        }
    }
    groups.sort_by(|left, right| by_code_units(left[0], right[0]));
    groups
}

#[cfg(test)]
mod tests {
    use super::strongly_connected;

    #[test]
    fn finds_each_group_of_names_that_lead_to_each_other() {
        let names = ["f", "a", "b", "c", "d", "e"];
        let edges = [
            ("a", "b"),
            ("b", "c"),
            ("c", "a"),
            ("c", "d"),
            ("d", "e"),
            ("e", "d"),
            ("e", "outside"),
            ("f", "f"),
            ("f", "a"),
        ];
        assert_eq!(strongly_connected(&names, edges), [vec!["a", "b", "c"], vec!["d", "e"]]);
    }

    #[test]
    fn a_way_without_a_way_back_is_no_group() {
        let names = ["a", "b", "c"];
        assert!(strongly_connected(&names, [("a", "b"), ("b", "c"), ("a", "c")]).is_empty());
    }
}
