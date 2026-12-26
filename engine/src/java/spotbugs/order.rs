//! The order SpotBugs visits the classes of a run in. What it knows about a field while it looks at one class
//! depends on the classes it has already seen. Measured on test code: the order starts as that of a Java hash
//! table keyed by the class name with slashes, sized for the number of classes of the run. A class that calls a
//! class not visited yet is put off until the others are done, and the classes put off come last first. Calls
//! between classes that call each other, directly or through others, put nothing off.
use super::names;
use crate::java::types::index::TypeIndex;
use std::collections::{HashMap, HashSet};

pub fn java_hash(text: &str) -> u32 {
    text.encode_utf16()
        .fold(0u32, |hash, unit| hash.wrapping_mul(31).wrapping_add(u32::from(unit)))
}

fn capacity(classes: usize) -> u32 {
    let mut size = 16u32;
    while classes * 4 > size as usize * 3 {
        size *= 2;
    }
    size
}

fn slot(index: &TypeIndex, class: &str) -> u32 {
    let hash = java_hash(&names::binary_in(index, class).replace('.', "/"));
    (hash ^ (hash >> 16)) & (capacity(index.source_classes) - 1)
}

/// Groups of classes that call each other in a circle: every class gets the number of its group.
fn circles(calls: &HashMap<String, HashSet<String>>) -> HashMap<&str, usize> {
    let mut circles = Circles {
        calls,
        found: HashMap::new(),
        entered: HashMap::new(),
        open: Vec::new(),
    };
    for start in calls.keys() {
        if !circles.entered.contains_key(start.as_str()) {
            circles.follow(start);
        }
    }
    circles.found
}

/// Tarjan's search for the classes that reach each other.
struct Circles<'c> {
    calls: &'c HashMap<String, HashSet<String>>,
    found: HashMap<&'c str, usize>,
    /// The number each class was entered with, and the lowest number it reaches.
    entered: HashMap<&'c str, (usize, usize)>,
    open: Vec<&'c str>,
}

impl<'c> Circles<'c> {
    fn enter(&mut self, class: &'c str) -> (&'c str, Vec<&'c str>) {
        let number = self.entered.len();
        self.entered.insert(class, (number, number));
        self.open.push(class);
        (class, callees(self.calls, class))
    }

    fn follow(&mut self, start: &'c str) {
        let mut path = vec![self.enter(start)];
        while let Some((class, rest)) = path.last_mut() {
            let class = *class;
            match rest.pop() {
                Some(next) if !self.entered.contains_key(next) => path.push(self.enter(next)),
                Some(next) if self.found.contains_key(next) => {}
                Some(next) => self.lower(class, self.entered[next].0),
                None => {
                    path.pop();
                    self.leave(class, path.last().map(|(above, _)| *above));
                }
            }
        }
    }

    fn lower(&mut self, class: &'c str, reached: usize) {
        if let Some((_, lowest)) = self.entered.get_mut(class) {
            *lowest = reached.min(*lowest);
        }
    }

    /// Every class `class` calls has been followed.
    fn leave(&mut self, class: &'c str, above: Option<&'c str>) {
        let (first, lowest) = self.entered[class];
        if let Some(above) = above {
            self.lower(above, lowest);
        }
        if first != lowest {
            return;
        }
        while let Some(member) = self.open.pop() {
            self.found.insert(member, first);
            if member == class {
                break;
            }
        }
    }
}

fn callees<'c>(calls: &'c HashMap<String, HashSet<String>>, class: &str) -> Vec<&'c str> {
    calls
        .get(class)
        .into_iter()
        .flatten()
        .map(String::as_str)
        .filter(|callee| calls.contains_key(*callee))
        .collect()
}

/// Where each class of the run comes in SpotBugs' order: whether it is put off, and its place in the hash table.
pub type Rank = (bool, u32);

pub struct Visits {
    places: HashMap<String, (bool, u32)>,
}

impl Visits {
    pub fn of(index: &TypeIndex, calls: &HashMap<String, HashSet<String>>) -> Visits {
        let groups = circles(calls);
        let mut classes: Vec<(&str, u32)> = calls.keys().map(|class| (class.as_str(), slot(index, class))).collect();
        classes.sort_by_key(|(_, place)| *place);
        let mut places: HashMap<String, (bool, u32)> = HashMap::new();
        for (class, place) in classes {
            let waits = callees(calls, class).into_iter().any(|callee| {
                groups.get(callee) != groups.get(class)
                    && places.get(callee).is_none_or(|(late, at)| *late || *at >= place)
            });
            places.insert(class.to_string(), (waits, place));
        }
        Visits { places }
    }

    /// Where the class comes in the visit: a class with a smaller rank is done before. Classes put off come
    /// after all others, the highest slot first. Two classes in the same slot come in the order the classes
    /// were handed over, which the sources do not tell: they share a rank and neither is before the other.
    pub fn rank(&self, class: &str) -> Option<Rank> {
        self.places
            .get(class)
            .map(|(late, place)| (*late, if *late { u32::MAX - place } else { *place }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph(edges: &[(&str, &str)]) -> HashMap<String, HashSet<String>> {
        let mut calls: HashMap<String, HashSet<String>> = HashMap::new();
        for (from, to) in edges {
            calls.entry(from.to_string()).or_default().insert(to.to_string());
            calls.entry(to.to_string()).or_default();
        }
        calls
    }

    #[test]
    fn hashes_like_java_strings() {
        assert_eq!(java_hash(""), 0);
        assert_eq!(java_hash("ab"), 3105);
        assert_eq!(
            java_hash("p/Outer$Inner"),
            "p/Outer$Inner"
                .bytes()
                .fold(0u32, |hash, byte| hash.wrapping_mul(31).wrapping_add(u32::from(byte)))
        );
    }

    #[test]
    fn grows_like_a_java_hash_map() {
        assert_eq!([0, 12, 13, 24, 25, 48, 49].map(capacity), [16, 16, 32, 32, 64, 64, 128]);
    }

    #[test]
    fn groups_classes_that_call_each_other() {
        let calls = graph(&[
            ("a", "b"),
            ("b", "c"),
            ("c", "a"),
            ("c", "d"),
            ("d", "e"),
            ("e", "d"),
            ("e", "f"),
        ]);
        let groups = circles(&calls);
        assert_eq!(groups["a"], groups["b"]);
        assert_eq!(groups["b"], groups["c"]);
        assert_eq!(groups["d"], groups["e"]);
        assert_ne!(groups["a"], groups["d"]);
        assert_ne!(groups["d"], groups["f"]);
        assert_ne!(groups["a"], groups["f"]);
    }

    #[test]
    fn walks_a_long_chain_without_recursion() {
        let names: Vec<String> = (0..200_000).map(|number| format!("c{number}")).collect();
        let edges: Vec<(&str, &str)> = names
            .windows(2)
            .map(|pair| (pair[0].as_str(), pair[1].as_str()))
            .collect();
        let calls = graph(&edges);
        let groups = circles(&calls);
        assert_eq!(groups.values().collect::<HashSet<_>>().len(), names.len());
    }
}
