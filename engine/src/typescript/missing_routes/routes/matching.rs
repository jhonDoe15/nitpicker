use super::table::{Endpoint, Node};

#[derive(Clone, Debug)]
pub enum Segment {
    Text(String),
    Id,
    Glob(Vec<Option<String>>, bool),
}

pub struct Hit<'e> {
    pub endpoint: &'e Endpoint,
    pub is_guessed: bool,
}

fn fits(parts: &[Option<String>], name: &str) -> bool {
    let mut rest = name;
    let mut may_skip = false;
    for (at, part) in parts.iter().enumerate() {
        let Some(text) = part else {
            may_skip = true;
            continue;
        };
        let found = match (may_skip, at + 1 == parts.len()) {
            (false, false) => rest.strip_prefix(text.as_str()),
            (false, true) => (rest == text).then_some(""),
            (true, false) => rest.find(text.as_str()).map(|at| &rest[at + text.len()..]),
            (true, true) => rest.ends_with(text.as_str()).then_some(""),
        };
        let Some(found) = found else { return false };
        (rest, may_skip) = (found, false);
    }
    may_skip || rest.is_empty()
}

fn joined(nodes: &[Node]) -> String {
    let name = |node: &Node| match node {
        Node::Static(name) | Node::Prefix(name) => name.clone(),
        _ => "x".to_string(),
    };
    nodes.iter().map(name).collect::<Vec<_>>().join("/")
}

struct Walk<'s> {
    segments: &'s [Segment],
}

impl Walk<'_> {
    fn ending<'e>(&self, among: &[&'e Endpoint], depth: usize) -> Vec<Hit<'e>> {
        let ends = |endpoint: &&&Endpoint| {
            endpoint.pattern.len() == depth
                || endpoint.pattern.len() == depth + 1 && matches!(endpoint.pattern[depth], Node::OptionalCatchAll(_))
        };
        among
            .iter()
            .filter(ends)
            .map(|endpoint| Hit {
                endpoint,
                is_guessed: false,
            })
            .collect()
    }

    fn walk<'e>(&self, among: &[&'e Endpoint], depth: usize, at: usize) -> Vec<Hit<'e>> {
        if at == self.segments.len() {
            return self.ending(among, depth);
        }
        let next: Vec<&'e Endpoint> = among
            .iter()
            .copied()
            .filter(|each| each.pattern.len() > depth)
            .collect();
        if next.is_empty() {
            return Vec::new();
        }
        let of = |wanted: &dyn Fn(&Node) -> bool| -> Vec<&'e Endpoint> {
            next.iter()
                .copied()
                .filter(|each| wanted(&each.pattern[depth]))
                .collect()
        };
        let dynamic = of(&|node| matches!(node, Node::Dynamic(_)));
        let catch_all = of(&|node| matches!(node, Node::CatchAll(_) | Node::OptionalCatchAll(_)));
        let rest = |endpoints: &[&'e Endpoint]| -> Vec<Hit<'e>> {
            endpoints
                .iter()
                .map(|endpoint| Hit {
                    endpoint,
                    is_guessed: false,
                })
                .collect()
        };
        match &self.segments[at] {
            Segment::Text(text) => {
                let named = of(&|node| match node {
                    Node::Static(name) => name == text,
                    Node::Prefix(start) => text.starts_with(start.as_str()),
                    _ => false,
                });
                let mut found = self.walk(&named, depth + 1, at + 1);
                if found.is_empty() {
                    found = self.walk(&dynamic, depth + 1, at + 1);
                }
                if found.is_empty() {
                    found = rest(&catch_all);
                }
                found
            }
            Segment::Id if !dynamic.is_empty() || !catch_all.is_empty() => {
                let mut found = self.walk(&dynamic, depth + 1, at + 1);
                if found.is_empty() {
                    found = rest(&catch_all);
                }
                found
            }
            Segment::Id => self.guessed(&next, depth, at, &|node| matches!(node, Node::Static(_))),
            Segment::Glob(parts, is_single) => {
                let mut found = self.walk(&dynamic, depth + 1, at + 1);
                found.extend(rest(&catch_all));
                found.extend(self.guessed(&next, depth, at, &|node| match node {
                    Node::Static(name) | Node::Prefix(name) => fits(parts, name),
                    _ => false,
                }));
                if !is_single {
                    found.extend(self.several(&next, parts, depth, at));
                }
                if at + 1 == self.segments.len() && parts.iter().all(Option::is_none) {
                    found.extend(self.ending(among, depth).into_iter().map(|hit| Hit {
                        is_guessed: true,
                        ..hit
                    }));
                }
                found
            }
        }
    }

    fn guessed<'e>(&self, next: &[&'e Endpoint], depth: usize, at: usize, is: &dyn Fn(&Node) -> bool) -> Vec<Hit<'e>> {
        let named: Vec<&'e Endpoint> = next.iter().copied().filter(|each| is(&each.pattern[depth])).collect();
        self.walk(&named, depth + 1, at + 1)
            .into_iter()
            .map(|hit| Hit {
                is_guessed: true,
                ..hit
            })
            .collect()
    }

    fn several<'e>(&self, next: &[&'e Endpoint], parts: &[Option<String>], depth: usize, at: usize) -> Vec<Hit<'e>> {
        let longest = next.iter().map(|each| each.pattern.len()).max().unwrap_or(0);
        let mut found = Vec::new();
        for end in depth + 2..=longest {
            let held: Vec<&'e Endpoint> = next
                .iter()
                .copied()
                .filter(|each| each.pattern.len() >= end && fits(parts, &joined(&each.pattern[depth..end])))
                .collect();
            found.extend(self.walk(&held, end, at + 1).into_iter().map(|hit| Hit {
                is_guessed: true,
                ..hit
            }));
        }
        found
    }
}

pub fn lookup<'e>(endpoints: &'e [Endpoint], segments: &[Segment]) -> Vec<Hit<'e>> {
    let all: Vec<&Endpoint> = endpoints.iter().collect();
    Walk { segments }.walk(&all, 0, 0)
}
