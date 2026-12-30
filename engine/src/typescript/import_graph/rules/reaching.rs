//! Which modules a rule with `reachable` finds to reach each other. Rules of the same name share what they find, as
//! all the `allowed` ones do.
use super::links::{Links, Step};
use super::matching::{Ends, groups};
use crate::typescript::import_graph::config::patterns::Patterns;
use crate::typescript::import_graph::config::rules::{NOT_IN_ALLOWED, Rule};
use crate::typescript::import_graph::walk::Module;

/// What a module reaches that a rule is about.
pub struct Reaches<'g> {
    pub rule: &'g str,
    pub modules: Vec<(&'g str, Vec<Step<'g>>)>,
}

/// Whether a module a rule is about is reached, first asked for the module `from`.
pub struct Reached<'g> {
    pub rule: &'g str,
    pub value: bool,
    pub from: &'g str,
}

/// What is known of one module.
#[derive(Default)]
pub struct Reach<'g> {
    pub reaches: Vec<Reaches<'g>>,
    pub reached: Vec<Reached<'g>>,
}

struct Analysis<'a, 'g> {
    patterns: &'a Patterns,
    links: &'a mut Links<'g>,
    modules: &'g [Module],
    rule: &'g Rule,
}

/// Whether the pattern holds a `$1` or the like.
fn names_a_group(pattern: Option<&String>) -> bool {
    pattern.is_some_and(|text| {
        text.as_bytes()
            .windows(2)
            .any(|pair| pair[0] == b'$' && pair[1].is_ascii_digit())
    })
}

impl<'g> Analysis<'_, 'g> {
    /// The ends of the rule for a source, or with its groups left as they are written.
    fn ends(&self, from: Option<&str>) -> Result<Ends, String> {
        let groups = match from {
            Some(from) => groups(self.patterns, self.rule.sources(), from)?,
            None => Vec::new(),
        };
        Ok(Ends::new(self.patterns, &self.rule.to.paths, &groups))
    }

    fn starts(&self) -> Result<Vec<bool>, String> {
        let Some(sources) = self.rule.sources() else {
            return Ok(vec![false; self.modules.len()]);
        };
        let ends = Ends::new(self.patterns, sources, &[]);
        self.modules.iter().map(|module| ends.fits(&module.source)).collect()
    }

    fn add_reaches(&mut self, from: &'g str, reach: &mut Reach<'g>) -> Result<(), String> {
        let ends = self.ends(Some(from))?;
        for to in self.modules.iter().map(|module| module.source.as_str()) {
            if to == from || !ends.fits(to)? {
                continue;
            }
            let path = self.links.path(from, to);
            if path.is_empty() {
                continue;
            }
            let name = self.rule.name.as_str();
            match reach.reaches.iter_mut().find(|known| known.rule == name) {
                Some(known) => known.modules.push((to, path)),
                None => reach.reaches.push(Reaches {
                    rule: name,
                    modules: vec![(to, path)],
                }),
            }
        }
        Ok(())
    }

    fn is_asked(&self, to: &str, starts: &[(&'g str, Ends)]) -> Result<bool, String> {
        let rule = self.rule;
        if rule.to.reachable != Some(false) && rule.name != NOT_IN_ALLOWED && rule.module.is_none() {
            return Ok(false);
        }
        let paths = &rule.to.paths;
        if !names_a_group(paths.path.as_ref()) && !names_a_group(paths.path_not.as_ref()) {
            return self.ends(None)?.fits(to);
        }
        for (_, ends) in starts {
            if ends.fits(to)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn add_reached(&mut self, to: &str, starts: &[(&'g str, Ends)], reach: &mut Reach<'g>) -> Result<(), String> {
        for (from, ends) in starts {
            if to == *from || !ends.fits(to)? {
                continue;
            }
            let value = !self.links.path(from, to).is_empty();
            let name = self.rule.name.as_str();
            match reach.reached.iter_mut().find(|known| known.rule == name) {
                Some(known) => known.value |= value,
                None => reach.reached.push(Reached {
                    rule: name,
                    value,
                    from,
                }),
            }
            if value {
                break;
            }
        }
        Ok(())
    }

    fn add(&mut self, known: &mut [Reach<'g>]) -> Result<(), String> {
        let is_start = self.starts()?;
        let mut starts = Vec::new();
        for (module, _) in self.modules.iter().zip(&is_start).filter(|(_, is_start)| **is_start) {
            starts.push((module.source.as_str(), self.ends(Some(&module.source))?));
        }
        let reaches = self.rule.to.reachable == Some(true) || self.rule.name == NOT_IN_ALLOWED;
        for ((module, is_start), reach) in self.modules.iter().zip(is_start).zip(known) {
            if reaches && is_start {
                self.add_reaches(&module.source, reach)?;
            }
            if self.is_asked(&module.source, &starts)? {
                self.add_reached(&module.source, &starts, reach)?;
            }
        }
        Ok(())
    }
}

/// What the rules with `reachable` find, one entry for each module.
pub fn reach<'g>(
    patterns: &Patterns,
    links: &mut Links<'g>,
    modules: &'g [Module],
    rules: impl Iterator<Item = &'g Rule>,
) -> Result<Vec<Reach<'g>>, String> {
    let mut known: Vec<Reach> = modules.iter().map(|_| Reach::default()).collect();
    for rule in rules.filter(|rule| rule.to.reachable.is_some()) {
        let mut analysis = Analysis {
            patterns,
            links,
            modules,
            rule,
        };
        analysis.add(&mut known)?;
    }
    Ok(known)
}
