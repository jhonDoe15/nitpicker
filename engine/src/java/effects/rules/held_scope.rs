//! `rules/HeldScope.java`: `RemoteCallInTransaction` and `RemoteCallUnderLock`, a remote call made while a
//! transaction that touches the database, or a lock, is held.
use crate::java::effects::flow::program::Program;
use crate::java::effects::kinds::summaries::Summaries;
use crate::java::effects::kinds::table::{DATABASE, REMOTE};
use crate::java::effects::kinds::targets::Call;
use crate::java::effects::report::Report;
use crate::java::effects::scopes::{Scope, Scopes};
use std::rc::Rc;

pub const TRANSACTION: &str = "RemoteCallInTransaction";
pub const LOCK: &str = "RemoteCallUnderLock";

pub fn run(program: &Program, summaries: &Summaries, scopes: &Scopes<'_>, report: &mut Report) {
    let path = |site: &Call, kind: &str| summaries.at(program, site).get(kind).cloned();
    for scope in scopes.transactions() {
        let sites: Vec<Call> = scopes
            .sites(&scope)
            .into_iter()
            .filter(|site| !scopes.suspends(site))
            .collect();
        if sites.iter().any(|site| path(site, DATABASE).is_some()) {
            add(program, &path, TRANSACTION, &scope, &sites, report);
        }
    }
    for scope in scopes
        .locks()
        .into_iter()
        .filter(|scope| !scopes.memoized_loader(scope))
    {
        let sites: Vec<Call> = scopes
            .sites(&scope)
            .into_iter()
            .filter(|site| !scopes.fill_once(&scope, site))
            .collect();
        add(program, &path, LOCK, &scope, &sites, report);
    }
}

fn add(
    program: &Program,
    path: &dyn Fn(&Call, &str) -> Option<Rc<Vec<String>>>,
    rule: &'static str,
    scope: &Scope,
    sites: &[Call],
    report: &mut Report,
) {
    for site in sites {
        let Some(path) = path(site, REMOTE) else { continue };
        if *site.target.owner == *site.flow.owner_name() && program.anonymous(&site.target.owner) {
            continue;
        }
        let detail = format!("{}|{}|{}", site.flow.name(), scope.label, path.join(">"));
        let extra = vec![
            ("scope", scope.label.clone().into()),
            ("holder", scope.flow.name().into()),
            ("path", (*path).clone().into()),
        ];
        report.add(rule, &site.flow, site.index, detail, extra);
    }
}
