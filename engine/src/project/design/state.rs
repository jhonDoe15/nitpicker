//! The rules on state that leaves its owner: `mutable-state-escape` and `context-threading`.
use super::facts::{Call, Callable, Field, ParamUse, Type, TypeKind};
use super::index::{Index, listed, quoted};
use crate::project::rows::Row;
use rustc_hash::FxHashSet;

pub const ESCAPE: &str = "mutable-state-escape";
pub const THREADING: &str = "context-threading";
const LEAST_FIELDS: usize = 5;
const LEAST_PASSES: usize = 2;

/// The private field an exported member gives out as it is.
fn escaped<'f>(member: &Callable, index: &Index<'f>) -> Option<(&'f Type, &'f Field)> {
    let returned = member.returns_field.as_ref().filter(|_| member.exported)?;
    let owner = index.owner(member)?;
    let field = (owner.fields.iter()).find(|field| field.name == *returned && field.mutable && field.hidden)?;
    Some((owner, field))
}

fn escape(caller: &Callable, call: &Call, index: &Index) -> Option<Row> {
    let mutation = call.mutation.as_ref()?;
    let member = index.find_callable(&call.target)?;
    let (owner, field) = escaped(member, index)?;
    if owner.file == caller.file || caller.owner.as_ref() == Some(&owner.id) {
        return None;
    }
    let operation = match mutation.as_str() {
        "assign" => "an assignment".to_string(),
        other => format!("`{other}`"),
    };
    let (changer, surface) = (index.name(caller), index.name(member));
    let message = format!(
        "{changer} changes the private `{}` of {owner} through the value `{surface}` returns ({operation}), so {owner} \
         no longer controls its own state. Return a copy or a read-only view from `{surface}`, or add an operation to \
         {owner} that makes this change.",
        field.name,
        owner = owner.name,
    );
    let identity = format!("{}>{}:{mutation}", caller.id, member.id);
    let row = Row::enforceable(ESCAPE, &caller.file, identity, message);
    Some(row.symbol(changer).line(call.line))
}

pub fn escapes(index: &Index) -> Vec<Row> {
    let calls = (index.callables.iter()).flat_map(|caller| caller.calls.iter().map(move |call| (caller, call)));
    calls.filter_map(|(caller, call)| escape(caller, call, index)).collect()
}

/// A parameter of a callable.
type Place<'f> = (&'f str, usize);

fn context_type<'f>(callable: &Callable, position: usize, index: &Index<'f>) -> Option<&'f Type> {
    let found = index.find_type(callable.params.get(position)?.kind.as_deref()?)?;
    let is_context = matches!(found.kind, TypeKind::Class | TypeKind::Data | TypeKind::Interface);
    (is_context && found.fields.len() >= LEAST_FIELDS).then_some(found)
}

fn use_of<'f>(callable: &'f Callable, position: usize) -> Option<&'f ParamUse> {
    callable.param_uses.iter().find(|used| used.param == position)
}

/// The callables a parameter is passed to as it is, `None` when one of them takes it as another type.
fn next_hops<'f>(used: &ParamUse, of: &Type, index: &Index<'f>) -> Option<Vec<(&'f Callable, usize)>> {
    let hop = |target: &str, position: usize| {
        let callable = index.find_callable(target)?;
        let taken = callable.params.get(position)?.kind.as_ref()?;
        (*taken == of.id).then_some((callable, position))
    };
    (used.forwards.iter())
        .map(|forward| hop(&forward.target, forward.position))
        .collect()
}

/// What all callables that a parameter reaches read of it together, and which ones it is passed to. `None` when some
/// use of it cannot be told.
struct Thread<'f> {
    fields: FxHashSet<&'f str>,
    passes: Vec<&'f Callable>,
}

fn thread<'f>(start: (&'f Callable, usize), of: &Type, index: &Index<'f>) -> Option<Thread<'f>> {
    let mut thread = Thread {
        fields: FxHashSet::default(),
        passes: Vec::new(),
    };
    let mut seen: FxHashSet<Place> = FxHashSet::default();
    let mut pending = vec![start];
    let mut next = 0;
    while let Some(&(callable, position)) = pending.get(next) {
        next += 1;
        if !seen.insert((&callable.id, position)) {
            continue;
        }
        let Some(used) = use_of(callable, position) else {
            continue;
        };
        if used.opaque {
            return None;
        }
        let hops = next_hops(used, of, index)?;
        thread.fields.extend(used.fields.iter().map(String::as_str));
        thread.passes.extend(hops.iter().map(|(callable, _)| *callable));
        pending.extend(hops);
    }
    Some(thread)
}

fn threading<'f>(start: &'f Callable, position: usize, forwarded: &FxHashSet<Place>, index: &Index<'f>) -> Option<Row> {
    let of = context_type(start, position, index)?;
    if forwarded.contains(&(start.id.as_str(), position)) || index.is_published(start) {
        return None;
    }
    let Thread { fields, passes } = thread((start, position), of, index)?;
    let distinct: FxHashSet<&str> = passes.iter().map(|callable| callable.id.as_str()).collect();
    let leaves = passes.iter().any(|callable| callable.file != start.file);
    if fields.len() != 1 || distinct.len() < LEAST_PASSES || !leaves {
        return None;
    }
    let mut names: Vec<String> = Vec::new();
    for name in passes.iter().map(|callable| index.name(callable)) {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let read: Vec<&str> = fields.into_iter().collect();
    let (parameter, symbol) = (&start.params[position].name, index.name(start));
    let message = format!(
        "{symbol} takes the whole {of} ({} fields) as `{parameter}` and passes it on through {}, which together read \
         only {}. Pass only that, or a narrower type that has it, so callers need not build a whole {of}.",
        of.fields.len(),
        listed(&names),
        quoted(&read),
        of = of.name,
    );
    let row = Row::enforceable(THREADING, &start.file, format!("{}#{parameter}", start.id), message);
    Some(row.symbol(symbol).line(start.line))
}

pub fn threads(index: &Index) -> Vec<Row> {
    let uses = (index.callables.iter()).flat_map(|callable| &callable.param_uses);
    let forwarded: FxHashSet<Place> = uses
        .flat_map(|used| &used.forwards)
        .map(|hop| (hop.target.as_str(), hop.position))
        .collect();
    (index.callables.iter())
        .filter(|start| !start.entry)
        .flat_map(|start| (0..start.params.len()).map(move |position| (*start, position)))
        .filter_map(|(start, position)| threading(start, position, &forwarded, index))
        .collect()
}
