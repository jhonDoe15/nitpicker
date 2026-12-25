use super::unique::UniqueKeys;
use super::{Declared, Drop, Facts, Harm, Key, Use, Wrong};
use crate::engine::finding::Finding;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::Path;

const MOST_HELPERS: usize = 2;
const ADVICE: &str =
    "Let the failure through, or log it and return a result that tells \"none\" from \"could not load\".";

struct Known<'a> {
    by_name: HashMap<(&'a str, usize), Vec<&'a Declared>>,
    uses: HashMap<(&'a str, usize), Vec<(&'a str, &'a Use)>>,
    unique: RefCell<UniqueKeys>,
}

fn is_match(call: &Key, function: &Key) -> bool {
    let is_on_a_type = !call.is_method && function.is_method;
    let count = if is_on_a_type {
        call.count.checked_sub(1)
    } else {
        Some(call.count)
    };
    call.name == function.name && count == Some(function.count) && (call.is_method <= function.is_method)
}

impl<'a> Known<'a> {
    fn of(facts: &'a [Facts]) -> Known<'a> {
        let (mut by_name, mut uses): (HashMap<_, Vec<_>>, HashMap<_, Vec<_>>) = Default::default();
        for file in facts {
            for one in &file.declared {
                by_name
                    .entry((one.key.name.as_str(), one.key.count))
                    .or_default()
                    .push(one);
            }
            for one in &file.uses {
                uses.entry((one.of.name.as_str(), one.of.count))
                    .or_default()
                    .push((file.file.as_str(), one));
            }
        }
        Known {
            by_name,
            uses,
            unique: RefCell::default(),
        }
    }

    fn targets(&self, call: &Key) -> Vec<&'a Declared> {
        let counts = [Some(call.count), call.count.checked_sub(1)];
        let named = counts
            .into_iter()
            .flatten()
            .filter_map(|count| self.by_name.get(&(call.name.as_str(), count)));
        let found: Vec<&Declared> = named
            .flatten()
            .copied()
            .filter(|one| is_match(call, &one.key))
            .collect();
        let by_path: Vec<&Declared> = found
            .iter()
            .copied()
            .filter(|one| call.path.is_some() && one.key.path == call.path)
            .collect();
        if by_path.is_empty() { found } else { by_path }
    }

    fn is_a_failing_read(&self, read: &Key, is_certain: bool) -> bool {
        let all = self.targets(read);
        let own: Vec<&&Declared> = all.iter().filter(|one| !one.is_of_a_trait).collect();
        let cannot_fail = match own.as_slice() {
            [] => !all.is_empty() && all.iter().all(|one| one.cannot_fail),
            own => own.iter().any(|one| one.cannot_fail),
        };
        let gives_result = all.iter().filter(|one| one.gives_result).count();
        let is_known = !all.is_empty() && gives_result == all.len();
        !cannot_fail && (is_known || is_certain && (all.is_empty() || gives_result > 0))
    }

    fn is_refused(&self, file: &str, drop: &Drop, wrong: &Wrong) -> bool {
        let targets: Vec<&Declared> = wrong.target.iter().flat_map(|key| self.targets(key)).collect();
        let made = targets.iter().flat_map(|one| one.makes.iter().cloned());
        let tables: Vec<String> = wrong.table.iter().cloned().chain(made).collect();
        let may_be_refused = match wrong.harm {
            Harm::Again => true,
            Harm::Replaced => !targets.is_empty() && targets.iter().all(|one| one.only_inserts),
            Harm::Skipped { .. } => false,
        };
        may_be_refused && self.unique.borrow_mut().refuse(file, &tables, &drop.asked)
    }

    fn is_harmful(&self, wrong: &Wrong) -> bool {
        let allows = |key: &Key| self.targets(key).iter().any(|one| one.allows_duplicates);
        !(matches!(wrong.harm, Harm::Again) && wrong.target.as_ref().is_some_and(allows))
    }

    fn through(&self, helper: &Key, depth: usize, seen: &mut HashSet<Key>) -> Option<(&'a str, &'a Wrong)> {
        if depth == 0 || !seen.insert(helper.clone()) {
            return None;
        }
        let [only] = self.targets_of_helper(helper)[..] else {
            return None;
        };
        let counts = [helper.count, helper.count + 1];
        let uses = counts
            .iter()
            .filter_map(|count| self.uses.get(&(helper.name.as_str(), *count)))
            .flatten();
        let uses: Vec<&(&str, &Use)> = uses
            .filter(|(_, one)| is_match(&one.of, helper) && one.is_unwrapped == only.gives_result)
            .filter(|(_, one)| matches!(self.targets(&one.of)[..], [target] if std::ptr::eq(target, only)))
            .collect();
        let own = uses.iter().find_map(|(file, one)| {
            let wrong = one.wrong.as_ref().filter(|wrong| self.is_harmful(wrong))?;
            Some((*file, wrong))
        });
        own.or_else(|| {
            let next = uses.iter().filter_map(|(_, one)| one.handed_by.as_ref());
            next.into_iter().find_map(|next| self.through(next, depth - 1, seen))
        })
    }

    fn targets_of_helper(&self, helper: &Key) -> Vec<&'a Declared> {
        let named = self
            .by_name
            .get(&(helper.name.as_str(), helper.count))
            .into_iter()
            .flatten()
            .copied();
        let named = named.filter(|one| one.key.is_method == helper.is_method);
        named
            .filter(|one| helper.path.is_none() || one.key.path == helper.path)
            .collect()
    }
}

pub fn shown(file: &str) -> String {
    let path = Path::new(file);
    let root = path
        .ancestors()
        .skip(1)
        .find(|folder| folder.join("Cargo.toml").is_file());
    let short = root.and_then(|root| path.strip_prefix(root).ok()).unwrap_or(path);
    short.to_string_lossy().replace('\\', "/")
}

fn message(drop: &Drop, wrong: &Wrong, elsewhere: Option<&str>) -> String {
    let place = elsewhere
        .map(|file| format!(" of `{}`", shown(file)))
        .unwrap_or_default();
    let (what, line) = (&wrong.shown, wrong.line);
    let harm = match wrong.harm {
        Harm::Skipped { relied } => {
            format!(": {what} on line {line}{place} is skipped, and line {relied} goes on as if it had run")
        }
        Harm::Again => format!(", and {what} on line {line}{place} runs although there may be one already"),
        Harm::Replaced => format!(", and {what} on line {line}{place} replaces what is stored with it"),
    };
    format!(
        "When {} fails, that reads as \"nothing found\" here{harm}. {ADVICE}",
        drop.shown
    )
}

pub fn findings(rule: &str, facts: &[Facts], out: &mut Vec<Finding>) {
    let known = Known::of(facts);
    for file in facts {
        for drop in &file.drops {
            if drop
                .read
                .as_ref()
                .is_some_and(|read| !known.is_a_failing_read(read, drop.is_certain))
            {
                continue;
            }
            let own = drop.wrong.as_ref().filter(|wrong| known.is_harmful(wrong));
            let through = || {
                let helper = drop.handed_by.as_ref()?;
                known.through(helper, MOST_HELPERS, &mut HashSet::new())
            };
            let Some((at, wrong)) = own.map(|wrong| (file.file.as_str(), wrong)).or_else(through) else {
                continue;
            };
            if known.is_refused(&file.file, drop, wrong) {
                continue;
            }
            let elsewhere = Some(at).filter(|at| *at != file.file);
            out.push(Finding {
                file: file.file.clone(),
                line: drop.at.0,
                column: drop.at.1,
                rule: rule.to_string(),
                message: message(drop, wrong, elsewhere),
                symbol: None,
                priority: None,
                arguments: None,
                end: None,
            });
        }
    }
}
