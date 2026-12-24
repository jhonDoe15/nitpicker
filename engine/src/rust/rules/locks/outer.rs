use super::methods::{Facts, Held, Method};
use super::takes::{How, Take};
use std::collections::{HashMap, HashSet};
use std::path::Path;

type Name<'f> = (&'f Path, &'f str);

struct Site<'f> {
    caller: Name<'f>,
    around: Vec<&'f Take>,
}

#[derive(Default)]
pub struct Callers<'f> {
    methods: HashMap<Name<'f>, &'f Method>,
    sites: HashMap<Name<'f>, Vec<Site<'f>>>,
}

impl<'f> Callers<'f> {
    pub fn of(files: impl Iterator<Item = &'f Facts>) -> Callers<'f> {
        let mut callers = Callers::default();
        for facts in files {
            let package = facts.package.as_path();
            let mut around: HashMap<usize, Vec<&Take>> = HashMap::new();
            for held in &facts.held {
                for call in &held.calls {
                    around.entry(call.at).or_default().push(&held.take);
                }
            }
            for method in &facts.methods {
                callers.methods.insert((package, &method.id), method);
                for call in &method.calls {
                    let around = around.get(&call.at).cloned().unwrap_or_default();
                    let site = Site { caller: (package, &method.id), around };
                    callers.sites.entry((package, &call.target)).or_default().push(site);
                }
            }
        }
        callers
    }

    pub fn alone(&self, facts: &'f Facts, held: &'f Held) -> bool {
        self.runs_alone((&facts.package, &held.method), &mut HashSet::new())
    }

    pub fn around(&self, facts: &'f Facts, held: &'f Held, at: usize) -> Vec<&'f Take> {
        let covers = |lock: &&Held| {
            let same = lock.method == held.method && lock.take.at < held.take.at;
            same && lock.live.contains(&held.take.at) && lock.live.contains(&at)
        };
        let own = facts.held.iter().filter(covers).map(|lock| &lock.take);
        own.chain(self.always((&facts.package, &held.method))).collect()
    }

    fn runs_alone(&self, name: Name<'f>, seen: &mut HashSet<Name<'f>>) -> bool {
        let Some(method) = self.methods.get(&name) else { return false };
        if !method.shared || !seen.insert(name) {
            return true;
        }
        let sites = self.sites.get(&name).filter(|_| method.private);
        sites.is_some_and(|sites| sites.iter().all(|site| self.runs_alone(site.caller, seen)))
    }

    fn always(&self, name: Name<'f>) -> Vec<&'f Take> {
        let private = self.methods.get(&name).is_some_and(|method| method.private);
        let sites = self.sites.get(&name).filter(|_| private).into_iter().flatten();
        let mut shared = sites.filter(|site| !self.runs_alone(site.caller, &mut HashSet::new()));
        let Some(first) = shared.next() else { return Vec::new() };
        let others: Vec<_> = shared.collect();
        let everywhere = |lock: &&Take| others.iter().all(|site| site.around.iter().any(|one| one.path == lock.path));
        first.around.iter().copied().filter(everywhere).collect()
    }
}

pub fn excludes(one: &Take, other: &Take) -> bool {
    one.path == other.path && !(one.how == How::Read && other.how == How::Read)
}
