//! Some class path entries looked up as one. The names of an entry are listed once, with the entry; a request only
//! notes which entries hold classes of a package, so its class path costs little however many classes are on it.
use super::entries::{Archived, Stored};
use rustc_hash::FxHashMap;
use std::sync::{Arc, Mutex, PoisonError, Weak};

/// The entries, by position and in class path order, that hold classes with the same outer name.
enum Route {
    One(usize),
    Several(Vec<usize>),
}

impl Route {
    fn parts(&self) -> &[usize] {
        match self {
            Route::One(part) => std::slice::from_ref(part),
            Route::Several(parts) => parts,
        }
    }

    fn add(&mut self, part: usize) {
        match self {
            Route::One(first) => *self = Route::Several(vec![*first, part]),
            Route::Several(parts) => parts.push(part),
        }
    }
}

/// The entries of a request: those of its class path, then the JDK's, then those SpotBugs cannot load.
#[derive(Default)]
pub(super) struct Entries {
    pub(super) path: Vec<Arc<Archived>>,
    pub(super) jdk: Vec<Arc<Archived>>,
    pub(super) hidden: Vec<Arc<Archived>>,
}

impl Entries {
    fn in_order(&self) -> impl Iterator<Item = &Arc<Archived>> {
        self.path.iter().chain(&self.jdk).chain(&self.hidden)
    }
}

/// The first entry that has a name wins, like on a class path: a name that only the hidden entries of the class path
/// have is the JDK's when the JDK has it.
pub(super) struct Layer {
    parts: Vec<Arc<Archived>>,
    /// Where the hidden entries start.
    hidden: usize,
    /// By the name up to its last dot: the package, or the outer class.
    routes: FxHashMap<Arc<str>, Route>,
}

/// The layers some request holds now: the rule families of one source set mostly name the same class path.
static HELD: Mutex<Vec<Weak<Layer>>> = Mutex::new(Vec::new());

pub(super) fn outer(name: &str) -> &str {
    let dot = name.bytes().rposition(|byte| byte == b'.');
    dot.map_or("", |dot| &name[..dot])
}

impl Layer {
    /// The layer of the entries, shared with the requests that hold one. It is made under the lock, so that families of
    /// one source set that ask at the same time make it once.
    pub(super) fn of(entries: &Entries) -> Arc<Layer> {
        let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
        held.retain(|layer| layer.strong_count() > 0);
        if let Some(known) = held.iter().filter_map(Weak::upgrade).find(|layer| layer.holds(entries)) {
            return known;
        }
        let made = Arc::new(Layer::new(entries));
        held.push(Arc::downgrade(&made));
        made
    }

    fn new(entries: &Entries) -> Layer {
        let parts: Vec<Arc<Archived>> = entries.in_order().cloned().collect();
        let mut routes: FxHashMap<Arc<str>, Route> = FxHashMap::default();
        for (at, part) in parts.iter().enumerate() {
            for outer in part.names().within.keys() {
                match routes.get_mut(outer) {
                    Some(route) => route.add(at),
                    None => {
                        routes.insert(outer.clone(), Route::One(at));
                    }
                }
            }
        }
        Layer {
            hidden: parts.len() - entries.hidden.len(),
            parts,
            routes,
        }
    }

    fn holds(&self, entries: &Entries) -> bool {
        self.parts.len() - self.hidden == entries.hidden.len()
            && self.hidden == entries.path.len() + entries.jdk.len()
            && self
                .parts
                .iter()
                .zip(entries.in_order())
                .all(|(known, part)| Arc::ptr_eq(known, part))
    }

    fn within(&self, outer: &str) -> &[usize] {
        self.routes.get(outer).map_or(&[], Route::parts)
    }

    /// The class file a name stands for, and whether it is one of a hidden entry.
    pub(super) fn get(&self, name: &str) -> Option<(&Stored, bool)> {
        let parts = self.within(outer(name)).iter();
        let mut found = parts.filter_map(|part| Some((self.parts[*part].get(name)?, *part >= self.hidden)));
        found.next()
    }

    /// The names of the classes directly inside a package or an outer class, once per entry that has them.
    pub(super) fn inside(&self, outer: &str) -> impl Iterator<Item = &str> {
        self.within(outer).iter().flat_map(move |part| {
            let part = &self.parts[*part];
            let listed = part.names().within.get(outer).into_iter().flatten();
            listed.map(|at| &*part.classes[*at].0)
        })
    }

    /// The packages and outer classes that hold a listed class, whether they are listed themselves or not.
    pub(super) fn outers(&self) -> impl Iterator<Item = &str> {
        self.routes.keys().map(|name| &**name)
    }

    /// The class files listed, a name of several entries once per entry.
    pub(super) fn listed(&self) -> usize {
        self.parts.iter().map(|part| part.names().by_name.len()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::super::Origin;
    use super::super::class_names::{ClassNames, Known};
    use super::*;
    use crate::java::types::model::ClassInfo;
    use std::collections::HashSet;
    use std::path::PathBuf;

    fn entry(names: &[&str]) -> Arc<Archived> {
        let stored = |name: &&str| ((*name).into(), Stored::new(Origin::File(PathBuf::from(name).into())));
        Arc::new(Archived::of(names.iter().map(stored).collect()))
    }

    fn holds(names: &ClassNames, name: &str, entry: &Arc<Archived>) -> bool {
        let known = entry.get(name).expect("a class of the entry");
        matches!(names.get(name), Some(Known::Later(found)) if std::ptr::eq(found, known)) && names.wins(name, known)
    }

    #[test]
    fn a_name_is_the_sources_then_the_class_paths_then_the_jdks_then_a_hidden_entrys() {
        let all = ["p.Own", "p.Path", "p.Jdk", "p.Hidden"];
        let (first, second) = (entry(&all[..2]), entry(&all[..2]));
        let (jdk, hidden) = (entry(&all[..3]), entry(&all));
        let mut names = ClassNames::default();
        *names.entries() = Entries {
            path: vec![first.clone(), second.clone()],
            jdk: vec![jdk.clone()],
            hidden: vec![hidden.clone()],
        };
        assert!(holds(&names, "p.Own", &first));
        names.own.insert("p.Own".into(), ClassInfo::default());
        assert!(matches!(names.get("p.Own"), Some(Known::Ready(_))));
        assert!(holds(&names, "p.Path", &first) && !holds(&names, "p.Path", &second));
        assert!(holds(&names, "p.Jdk", &jdk) && holds(&names, "p.Hidden", &hidden));
        assert_eq!(all.map(|name| names.is_hidden(name)), [false, false, false, true]);
        assert!(names.get("p.Missing").is_none() && names.get("q.Own").is_none());
        names.entries().path.remove(0);
        assert!(holds(&names, "p.Path", &second));
    }

    #[test]
    fn nested_names_are_found_once_through_all_entries_and_sources() {
        let mut names = ClassNames::default();
        names.entries().path = vec![entry(&["p.A", "p.A.B", "p.A.B.C"]), entry(&["p.A.B", "p.A.D", "p.Z"])];
        names.own.insert("p.A.E".into(), ClassInfo::default());
        let outers = HashSet::from(["p.A".to_string()]);
        let mut nested: Vec<&str> = names.nested_in(&outers).into_iter().collect();
        nested.sort_unstable();
        assert_eq!(nested, ["p.A.B", "p.A.B.C", "p.A.D", "p.A.E"]);
        let mut inside: Vec<&str> = names.inside("p.A").into_iter().collect();
        inside.sort_unstable();
        assert_eq!(inside, ["p.A.B", "p.A.D", "p.A.E"]);
    }

    #[test]
    fn a_nested_name_counts_when_only_its_direct_outer_class_is_not_listed() {
        let listed = ["p.A", "p.A.1.Impl", "p.A..Impl", "p.A.1.2.Deep", "p.B.1.Other"];
        let mut names = ClassNames::default();
        names.entries().path = vec![entry(&listed)];
        names.own.insert("p.A.3.Own".into(), ClassInfo::default());
        let outers = HashSet::from(["p.A".to_string()]);
        let mut nested: Vec<&str> = names.nested_in(&outers).into_iter().collect();
        nested.sort_unstable();
        assert_eq!(nested, ["p.A..Impl", "p.A.1.Impl", "p.A.3.Own"]);
    }

    #[test]
    fn requests_share_a_look_up_only_for_the_same_entries_in_the_same_order_and_roles() {
        let (first, second) = (entry(&["p.A"]), entry(&["p.A"]));
        let of = |path: &[&Arc<Archived>], jdk: &[&Arc<Archived>]| {
            Layer::of(&Entries {
                path: path.iter().copied().cloned().collect(),
                jdk: jdk.iter().copied().cloned().collect(),
                hidden: Vec::new(),
            })
        };
        let known = of(&[&first, &second], &[]);
        assert!(Arc::ptr_eq(&known, &of(&[&first, &second], &[])));
        assert!(!Arc::ptr_eq(&known, &of(&[&second, &first], &[])));
        assert!(!Arc::ptr_eq(&known, &of(&[&first], &[])));
        let hidden = Entries {
            path: vec![first.clone()],
            jdk: Vec::new(),
            hidden: vec![second.clone()],
        };
        assert!(!Arc::ptr_eq(&known, &Layer::of(&hidden)));
    }
}
