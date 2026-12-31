use crate::rust::rules::per_item::batch::around::order::{feeds_the_next_pass, read_table, written_table};
use crate::rust::rules::per_item::batch::around::place::{one_off, other_work, passed_on, returned};
use crate::rust::rules::per_item::batch::around::{movable, worth_it};
use crate::rust::rules::per_item::batch::miss::asks_elsewhere;
use crate::rust::rules::per_item::batch::{Statement, depends_on_item, statement, text_differs_in, varies};
use crate::rust::rules::per_item::graph::Site;
use crate::rust::rules::per_item::queries::{Library, library};
use crate::rust::rules::per_item::shape::within;
use crate::rust::rules::support::{View, arguments, bound, outer_function};

#[derive(Clone)]
pub struct Helper {
    pub statement: Statement,
    pub library: Library,
    pub site: Site,
    pub keys: Vec<usize>,
    pub reads: Option<String>,
    pub writes: Option<String>,
}

pub fn parameters(view: &View, function: u32) -> Vec<u32> {
    let list = view
        .field(function, "parameters")
        .map_or_default(|list| view.children(list).to_vec());
    list.into_iter()
        .filter(|parameter| view.kind(*parameter) == "parameter")
        .collect()
}

pub fn reads_parameter(view: &View, call: u32, library: Library, parameter: u32) -> bool {
    let names = view
        .field(parameter, "pattern")
        .map_or_default(|pattern| bound(view, pattern));
    super::inputs(view, call, library)
        .into_iter()
        .any(|read| names.iter().any(|name| name == view.text(read)))
}

pub fn helper(view: &View, call: u32, library: Library) -> Option<Helper> {
    let function = outer_function(view, call)?;
    let queries = view
        .below(function)
        .filter(|inner| view.kind(*inner) == "call_expression" && self::library(view, *inner).is_some())
        .take(2)
        .count();
    if queries != 1 {
        return None;
    }
    let alone = other_work(view, function, call).is_empty();
    let statement = statement(view, call, library)?;
    let kept = statement == Statement::Lookup || passed_on(view, call) || returned(view, function, call);
    let elsewhere = statement == Statement::Lookup && asks_elsewhere(view, function, call);
    if !alone || elsewhere || one_off(view, call) || !kept || text_differs_in(view, function, call, library) {
        return None;
    }
    let keys: Vec<usize> = parameters(view, function)
        .into_iter()
        .enumerate()
        .filter(|(_, parameter)| reads_parameter(view, call, library, *parameter))
        .map(|(at, _)| at)
        .collect();
    let (reads, writes) = (read_table(view, call), written_table(view, call));
    (!keys.is_empty()).then(|| Helper {
        statement,
        library,
        site: Site::of(view, call),
        keys,
        reads,
        writes,
    })
}

pub fn varying_arguments(view: &View, around: u32, call: u32) -> Vec<usize> {
    let given = arguments(view, call).into_iter().enumerate();
    given
        .filter(|(_, argument)| varies(view, around, *argument))
        .map(|(at, _)| at)
        .collect()
}

pub fn batchable(view: &View, around: u32, call: u32, library: Library) -> Option<Statement> {
    let found = statement(view, call, library)?;
    let same = !text_differs_in(view, around, call, library)
        && !feeds_the_next_pass(view, around, &super::inputs(view, call, library));
    let repeated = same && depends_on_item(view, around, call, library) && within(view, around, call);
    let kept = found == Statement::Lookup || passed_on(view, call);
    (repeated && kept && movable(view, around, call, found) && worth_it(view, around, call)).then_some(found)
}
