mod database;
mod facts;
mod flow;
mod follow;
mod join;
mod read;
mod scope;
#[cfg(test)]
mod tests;

use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::per_item::graph::declared;
use crate::rust::rules::per_item::shape::deferred::{in_package, skipped_file};
use crate::rust::rules::support::{View, callee, outer_function};
pub use database::runs_on_postgres;
use database::{Form, has_models, is_postgres, uses_a_library};
use facts::{Facts, Helper, Place, Transaction};
use read::{Reading, place};
use scope::begun::{Begun, Lendable, begun_on, closures, function_name, named, parameters};
pub use scope::is_test_code;
use scope::statements::collect;
use scope::{File, Kind};
use std::collections::{BTreeMap, HashSet};
use std::sync::Mutex;

const ID: &str = "no-ignored-failure-in-transaction";

#[derive(Default)]
pub struct IgnoredFailureInTransaction(Mutex<BTreeMap<String, Facts>>);

fn gives_result(view: &View, function: u32) -> bool {
    view.field(function, "return_type")
        .is_some_and(|ty| view.text(ty).contains("Result"))
}

fn transaction(
    file: &File,
    begun: Begun,
    models: bool,
    helpers: &[Helper],
    nested: &HashSet<u32>,
) -> Option<Transaction> {
    let view = &file.view;
    let Begun {
        mut scope,
        call,
        is_async,
        name,
    } = begun;
    let on = begun_on(file, call);
    if on.is_some_and(|on| nested.contains(&on)) {
        return None;
    }
    let is_named = scope.kind == Kind::Named;
    let form = match (is_named, callee(view, call)) {
        (true, Some("begin")) => Form::Begin,
        (true, _) => Form::Transaction,
        (false, _) => Form::Closure { is_async },
    };
    let found = collect(file, &mut scope, models);
    if found.is_kept_elsewhere || is_named && found.commits.is_empty() || !is_postgres(view, form) {
        return None;
    }
    let lent_to = on.and_then(|on| holder(file, on, call, helpers));
    let savepoint = match form {
        Form::Begin => format!("{name}.begin()"),
        Form::Transaction => format!("{name}.transaction()"),
        Form::Closure { .. } => format!("{name}.transaction(..)"),
    };
    let reading = Reading {
        file,
        scope: &scope,
        is_async,
        gives_result: true,
    };
    let statements = reading.statements(found);
    Some(Transaction {
        function: function_name(view, call),
        name: is_named.then_some(name),
        savepoint,
        lent_to,
        statements,
    })
}

fn holder(file: &File, on: u32, call: u32, helpers: &[Helper]) -> Option<(Place, usize)> {
    let function = place(&file.view, outer_function(&file.view, call)?);
    let mut holding = helpers
        .iter()
        .filter(|helper| helper.place == function && helper.parameter == file.view.text(on));
    holding.next().map(|helper| (function.clone(), helper.position))
}

fn helper(file: &File, lendable: Lendable, models: bool) -> Option<Helper> {
    let view = &file.view;
    let Lendable {
        mut scope,
        function,
        position,
        count,
    } = lendable;
    let parameter = scope.names.iter().next().map(|node| view.text(*node).to_string())?;
    let is_async = file.bindings.body(scope.end).is_some_and(|body| body.is_async);
    let gives_result = gives_result(view, function);
    let found = collect(file, &mut scope, models);
    let controls = found.controls.iter().map(|(_, control)| *control).collect();
    let statements = Reading {
        file,
        scope: &scope,
        is_async,
        gives_result,
    }
    .statements(found);
    let name = view.field(function, "name").map(|name| view.text(name).to_string())?;
    let (place, path) = (place(view, function), declared(view, function));
    Some(Helper {
        place,
        path,
        name,
        parameter,
        position,
        count,
        gives_result,
        controls,
        statements,
    })
}

fn nested_in(file: &File, begun: &[Begun]) -> HashSet<u32> {
    let own = begun.iter().flat_map(|one| one.scope.names.iter().copied());
    let lent = file.bindings.all().iter().filter(|binding| {
        let ty = file
            .view
            .field(binding.holder, "type")
            .map_or("", |ty| file.view.text(ty));
        ty.contains("Transaction") || ty.contains("Txn")
    });
    own.chain(lent.map(|binding| binding.node)).collect()
}

fn endless(view: &View) -> Vec<String> {
    if !view.file.text.contains("-> !") {
        return Vec::new();
    }
    let never = |function: &u32| {
        view.field(*function, "return_type")
            .is_some_and(|ty| view.kind(ty) == "never_type")
    };
    let functions = view
        .all()
        .filter(|node| view.kind(*node) == "function_item")
        .filter(never);
    functions
        .filter_map(|function| view.field(function, "name"))
        .map(|name| view.text(name).to_string())
        .collect()
}

pub fn is_a_test_file(file: &SourceFile) -> bool {
    in_package(file)
        .1
        .with_extension("")
        .components()
        .any(|part| part.as_os_str() == "tests")
}

impl IgnoredFailureInTransaction {
    fn keep(&self, path: &str, facts: Facts) {
        if let Ok(mut known) = self.0.lock() {
            known.insert(path.to_string(), facts);
        }
    }
}

impl FileRule for IgnoredFailureInTransaction {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, _out: &mut Vec<Finding>) {
        let view = View::of(file);
        let endless = endless(&view);
        if skipped_file(file) || is_a_test_file(file) || !uses_a_library(&view) {
            self.keep(
                &file.path,
                Facts {
                    endless,
                    ..Facts::default()
                },
            );
            return;
        }
        let models = has_models(&view);
        let file = File::of(view);
        let begun: Vec<Begun> = named(&file).into_iter().chain(closures(&file)).collect();
        let nested = nested_in(&file, &begun);
        let helpers: Vec<Helper> = parameters(&file)
            .into_iter()
            .filter_map(|lendable| helper(&file, lendable, models))
            .collect();
        let transactions = begun
            .into_iter()
            .filter_map(|one| transaction(&file, one, models, &helpers, &nested))
            .collect();
        self.keep(
            &file.view.file.path,
            Facts {
                transactions,
                helpers,
                endless,
            },
        );
    }

    fn finish(&self, _project: &crate::engine::Project, out: &mut Vec<Finding>) {
        let known = self
            .0
            .lock()
            .map(|mut known| std::mem::take(&mut *known))
            .unwrap_or_default();
        let facts: Vec<Facts> = known.into_values().collect();
        join::findings(ID, &facts, out);
    }
}
