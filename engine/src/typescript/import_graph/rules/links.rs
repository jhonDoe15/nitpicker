//! The modules of a cruise as a graph: which of them reach each other, along which path, and which path leads back.
//! The paths are the ones dependency-cruiser finds, step for step, so they start at the first edge that gets there.
use crate::typescript::import_graph::walk::Module;
use crate::typescript::import_graph::walk::types::Kind;
use serde::Serialize;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Step<'g> {
    pub name: &'g str,
    pub dependency_types: &'g [Kind],
}

struct Edge<'g> {
    to: usize,
    step: Step<'g>,
}

/// The nodes one search came to, forgotten by starting the next round.
struct Visited {
    rounds: Vec<u32>,
    round: u32,
}

impl Visited {
    fn start(&mut self) {
        self.round += 1;
    }

    fn has(&self, node: usize) -> bool {
        self.rounds[node] == self.round
    }

    fn add(&mut self, node: usize) {
        self.rounds[node] = self.round;
    }
}

pub struct Links<'g> {
    nodes: HashMap<&'g str, usize>,
    edges: Vec<Vec<Edge<'g>>>,
    components: Vec<usize>,
    /// The nodes with an edge to each node, filled in when a rule first asks who reaches whom.
    into: Vec<Vec<usize>>,
    reaching: HashMap<usize, Rc<Vec<bool>>>,
    visited: Visited,
}

fn edges<'g>(module: &'g Module, nodes: &HashMap<&'g str, usize>) -> Result<Vec<Edge<'g>>, String> {
    let edge = |name: &'g str, types: &'g [Kind]| {
        let to = nodes.get(name).ok_or_else(|| format!("no module for {name}"))?;
        Ok(Edge {
            to: *to,
            step: Step {
                name,
                dependency_types: types,
            },
        })
    };
    let dependencies = module.dependencies.iter();
    dependencies
        .map(|dependency| edge(&dependency.resolved, &dependency.dependency_types))
        .collect()
}

struct Frame {
    node: usize,
    index: usize,
    low: usize,
    next: usize,
}

/// The strongly connected component of each node, by Tarjan's algorithm with a stack of its own.
fn components(edges: &[Vec<Edge>]) -> Vec<usize> {
    const NONE: usize = usize::MAX;
    let mut order = vec![NONE; edges.len()];
    let mut component = vec![NONE; edges.len()];
    let (mut entered, mut open, mut frames) = (0, Vec::new(), Vec::<Frame>::new());
    for start in 0..edges.len() {
        let mut enter = (order[start] == NONE).then_some(start);
        loop {
            if let Some(node) = enter.take() {
                order[node] = entered;
                open.push(node);
                frames.push(Frame {
                    node,
                    index: entered,
                    low: entered,
                    next: 0,
                });
                entered += 1;
            }
            let Some(frame) = frames.last_mut() else { break };
            if let Some(edge) = edges[frame.node].get(frame.next) {
                frame.next += 1;
                if order[edge.to] == NONE {
                    enter = Some(edge.to);
                } else if component[edge.to] == NONE {
                    frame.low = frame.low.min(order[edge.to]);
                }
                continue;
            }
            let (node, index, low) = (frame.node, frame.index, frame.low);
            frames.pop();
            while low == index && component[node] == NONE {
                component[open.pop().expect("the nodes of the component")] = index;
            }
            if let Some(parent) = frames.last_mut() {
                parent.low = parent.low.min(low);
            }
        }
    }
    component
}

struct Search<'s, 'g> {
    edges: &'s [Vec<Edge<'g>>],
    visited: &'s mut Visited,
    goal: usize,
}

impl<'g> Search<'_, 'g> {
    /// The steps back to the goal from `current` on, the last one first; `within` says which nodes can get there.
    fn cycle(&mut self, current: (usize, Step<'g>), within: &dyn Fn(usize) -> bool) -> Vec<(usize, Step<'g>)> {
        let edges = self.edges;
        let onward: Vec<&Edge<'g>> = edges[current.0]
            .iter()
            .filter(|edge| !self.visited.has(edge.to))
            .collect();
        if let Some(back) = onward.iter().find(|edge| edge.to == self.goal) {
            let mut steps = vec![(back.to, back.step)];
            if current.0 != self.goal {
                steps.push(current);
            }
            return steps;
        }
        for edge in onward {
            self.visited.add(edge.to);
            if !within(edge.to) {
                continue;
            }
            let mut steps = self.cycle((edge.to, edge.step), within);
            if !steps.is_empty() && steps.iter().all(|(node, _)| *node != current.0) {
                steps.push(current);
                return steps;
            }
        }
        Vec::new()
    }

    /// The steps from `from` to the goal, the last one first.
    fn path(&mut self, from: usize, within: &[bool]) -> Vec<Step<'g>> {
        self.visited.add(from);
        let edges = self.edges;
        for edge in &edges[from] {
            if self.visited.has(edge.to) {
                continue;
            }
            if edge.to == self.goal {
                return vec![edge.step];
            }
            if within[edge.to] {
                let mut steps = self.path(edge.to, within);
                if !steps.is_empty() {
                    steps.push(edge.step);
                    return steps;
                }
            }
        }
        Vec::new()
    }
}

impl<'g> Links<'g> {
    /// Of modules that share a source the last one counts, at the place of the first.
    pub fn new(modules: &'g [Module]) -> Result<Links<'g>, String> {
        let mut nodes: HashMap<&str, usize> = HashMap::new();
        let mut last: Vec<&Module> = Vec::new();
        for module in modules {
            let node = *nodes.entry(module.source.as_str()).or_insert(last.len());
            if node == last.len() {
                last.push(module);
            } else {
                last[node] = module;
            }
        }
        let edges: Vec<Vec<Edge>> = last
            .iter()
            .map(|module| edges(module, &nodes))
            .collect::<Result<_, _>>()?;
        Ok(Links {
            components: components(&edges),
            visited: Visited {
                rounds: vec![0; edges.len()],
                round: 0,
            },
            into: Vec::new(),
            reaching: HashMap::new(),
            nodes,
            edges,
        })
    }

    /// The way back to `source` that starts with its dependency on `target`, empty when there is none.
    pub fn cycle(&mut self, source: &str, target: &str) -> Vec<Step<'g>> {
        let (Some(goal), Some(next)) = (self.nodes.get(source).copied(), self.nodes.get(target).copied()) else {
            return Vec::new();
        };
        let components = &self.components;
        let Some(first) = self.edges[goal].iter().find(|edge| edge.to == next) else {
            return Vec::new();
        };
        if components[goal] != components[next] {
            return Vec::new();
        }
        self.visited.start();
        let mut search = Search {
            edges: &self.edges,
            visited: &mut self.visited,
            goal,
        };
        let steps = search.cycle((next, first.step), &|node| components[node] == components[goal]);
        steps.into_iter().rev().map(|(_, step)| step).collect()
    }

    /// Which nodes lead to `goal`, itself among them.
    fn reaching(&mut self, goal: usize) -> Rc<Vec<bool>> {
        if let Some(known) = self.reaching.get(&goal) {
            return Rc::clone(known);
        }
        if self.into.is_empty() {
            self.into = vec![Vec::new(); self.edges.len()];
            for (from, edges) in self.edges.iter().enumerate() {
                for edge in edges {
                    self.into[edge.to].push(from);
                }
            }
        }
        let mut reaching = vec![false; self.edges.len()];
        let mut open = vec![goal];
        while let Some(node) = open.pop() {
            if !std::mem::replace(&mut reaching[node], true) {
                open.extend(&self.into[node]);
            }
        }
        let reaching = Rc::new(reaching);
        self.reaching.insert(goal, Rc::clone(&reaching));
        reaching
    }

    /// The path from one module to another, empty when there is none.
    pub fn path(&mut self, from: &str, to: &str) -> Vec<Step<'g>> {
        let (Some(from), Some(goal)) = (self.nodes.get(from).copied(), self.nodes.get(to).copied()) else {
            return Vec::new();
        };
        let within = self.reaching(goal);
        if !within[from] {
            return Vec::new();
        }
        self.visited.start();
        let mut search = Search {
            edges: &self.edges,
            visited: &mut self.visited,
            goal,
        };
        let mut steps = search.path(from, &within);
        steps.reverse();
        steps
    }
}
