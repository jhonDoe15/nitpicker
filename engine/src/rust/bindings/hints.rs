//! Declared-type hints: the type the source gives a value, read from an annotation, a parameter, a
//! struct field, a static, a function's return type, a constructor (`Vec::new()`,
//! `HashMap::with_capacity(..)`), a macro (`vec![..]`) or a lock or borrow method called on a
//! value whose type is known (`self.state.lock()` on a field declared `Mutex<T>`).
use crate::rust::rules::support::{View, callee, receiver};
use std::collections::HashMap;

/// A guard a lock, borrow or span hands out, held until it is dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guard {
    Mutex,
    Read,
    Write,
    Ref,
    RefMut,
    /// The `Ref` of a Tokio `watch::Receiver`.
    WatchRef,
    /// A `tracing` span entered with `enter()` or `entered()`.
    Span,
}

/// What the source says about the type of a value.
#[derive(Clone, Debug, PartialEq)]
pub enum Hint {
    /// A type as written: an annotation, parameter, field, static or return type, or the type a
    /// constructor call or macro names.
    Written(String),
    /// A guard a lock or borrow method returned, with the written type of what it was taken from.
    Guard(Guard, String),
    /// The source does not say.
    Unknown,
}

impl Hint {
    /// The guard the hint names: one a method returned, or a written guard type such as
    /// `MutexGuard<'_, T>`.
    pub fn guard(&self) -> Option<Guard> {
        match self {
            Hint::Guard(guard, _) => Some(*guard),
            Hint::Written(text) => written_guard(text),
            Hint::Unknown => None,
        }
    }
}

const MUTEX: &str = "Mutex";
const RW_LOCK: &str = "RwLock";
const REF_CELL: &str = "RefCell";
const RECEIVER: &str = "Receiver";
const SPAN: &str = "Span";
const WATCH: &str = "watch::";

/// Guard types by the name their written type ends in.
const GUARD_TYPES: &[(&str, Guard)] = &[
    ("MutexGuard", Guard::Mutex),
    ("OwnedMutexGuard", Guard::Mutex),
    ("MappedMutexGuard", Guard::Mutex),
    ("RwLockReadGuard", Guard::Read),
    ("OwnedRwLockReadGuard", Guard::Read),
    ("RwLockWriteGuard", Guard::Write),
    ("OwnedRwLockWriteGuard", Guard::Write),
    ("Ref", Guard::Ref),
    ("RefMut", Guard::RefMut),
    ("Entered", Guard::Span),
    ("EnteredSpan", Guard::Span),
];

/// The methods that return a guard, by the name the receiver's type ends in.
const GUARD_METHODS: &[(&str, &str, Guard)] = &[
    ("lock", MUTEX, Guard::Mutex),
    ("try_lock", MUTEX, Guard::Mutex),
    ("blocking_lock", MUTEX, Guard::Mutex),
    ("lock_owned", MUTEX, Guard::Mutex),
    ("read", RW_LOCK, Guard::Read),
    ("try_read", RW_LOCK, Guard::Read),
    ("blocking_read", RW_LOCK, Guard::Read),
    ("write", RW_LOCK, Guard::Write),
    ("try_write", RW_LOCK, Guard::Write),
    ("blocking_write", RW_LOCK, Guard::Write),
    ("borrow", REF_CELL, Guard::Ref),
    ("borrow_mut", REF_CELL, Guard::RefMut),
    ("borrow", RECEIVER, Guard::WatchRef),
    ("borrow_and_update", RECEIVER, Guard::WatchRef),
    ("enter", SPAN, Guard::Span),
    ("entered", SPAN, Guard::Span),
];

/// Calls that hand on the value they are called on, or panic: a guard passes through them.
const UNWRAPS: &[&str] = &["unwrap", "expect", "unwrap_or_else"];

/// Gives the hint of the binding an identifier reads.
pub type Known<'k> = &'k dyn Fn(u32) -> Hint;

/// Whether a call is `x.unwrap()`, `x.expect(..)` or `x.unwrap_or_else(..)`, which hand on `x`.
pub fn unwraps(view: &View, call: u32) -> bool {
    let named = callee(view, call).is_some_and(|name| UNWRAPS.contains(&name));
    named && receiver(view, call).is_some()
}

/// Associated functions whose result is the type they are called on.
const CONSTRUCTORS: &[&str] = &["new", "with_capacity", "default", "from", "from_iter", "new_in"];

/// Types that deref to the type they wrap, so a lock inside one is still locked through it.
const WRAPPERS: &[&str] = &["Arc", "Rc", "Box", "LazyLock"];

/// Macros whose expansion has a fixed type.
const MACROS: &[(&str, &str)] = &[("vec", "Vec"), ("format", "String")];

/// The path a type or call names. SEAM for the crate model (#3986, PR #4031): it will resolve the
/// path through the file's `use` items and the crate's dependencies; until then this is the text
/// as written, so a bare `Mutex` may be std's, Tokio's or parking_lot's, and only a written
/// `tokio::sync::Mutex` says which.
pub fn written_path(text: &str) -> &str {
    text.trim()
}

/// The name a type's text ends in, references, lifetimes and `Arc`/`Rc`/`Box` taken off: `Mutex`
/// for `&'a Arc<std::sync::Mutex<Vec<u8>>>`.
pub fn base(text: &str) -> &str {
    let mut at = written_path(text);
    loop {
        at = at.trim_start_matches('&').trim_start();
        if at.starts_with('\'') {
            at = at.split_once(' ').map_or("", |(_, rest)| rest);
        }
        at = at.strip_prefix("mut ").unwrap_or(at).trim_start();
        let (head, rest) = at.split_once('<').unwrap_or((at, ""));
        let head = head.trim().trim_end_matches("::");
        let name = head.rsplit("::").next().unwrap_or(head);
        if rest.is_empty() || !WRAPPERS.contains(&name) {
            return name;
        }
        at = rest.strip_suffix('>').unwrap_or(rest);
    }
}

fn written_guard(text: &str) -> Option<Guard> {
    let name = base(text);
    let guard = GUARD_TYPES.iter().find(|(written, _)| *written == name).map(|(_, guard)| *guard)?;
    let watched = guard == Guard::Ref && written_path(text).contains(WATCH);
    Some(if watched { Guard::WatchRef } else { guard })
}

/// Reads the type the source gives a value, from the items of the file and, through `known`, the
/// hints of the bindings an identifier reads.
pub struct Typer<'v, 'f> {
    view: &'v View<'f>,
    structs: HashMap<&'f str, u32>,
    functions: HashMap<&'f str, Vec<u32>>,
    statics: HashMap<&'f str, u32>,
}

impl<'v, 'f> Typer<'v, 'f> {
    /// The typer of a file: its structs, functions and statics by name.
    pub fn new(view: &'v View<'f>) -> Typer<'v, 'f> {
        let (structs, functions, statics) = (HashMap::new(), HashMap::new(), HashMap::new());
        let mut typer = Typer { view, structs, functions, statics };
        for node in view.all() {
            let Some(name) = view.field(node, "name").map(|name| view.text(name)) else { continue };
            match view.kind(node) {
                "struct_item" => {
                    typer.structs.entry(name).or_insert(node);
                }
                "function_item" => typer.functions.entry(name).or_default().push(node),
                "static_item" | "const_item" => {
                    if let Some(ty) = view.field(node, "type") {
                        typer.statics.entry(name).or_insert(ty);
                    }
                }
                _ => {}
            }
        }
        typer
    }

    /// The hint of a binding: its type annotation if it has one, else its value's.
    pub fn declared(&self, ty: Option<u32>, value: Option<u32>, known: Known) -> Hint {
        match (ty, value) {
            (Some(ty), _) => self.written(ty),
            (None, Some(value)) => self.value(value, known),
            (None, None) => Hint::Unknown,
        }
    }

    /// A written type, `Self` read as the type of the `impl` around it.
    pub fn written(&self, ty: u32) -> Hint {
        let text = self.view.text(ty);
        let text = if text == "Self" { self.impl_type(ty) } else { Some(text) };
        text.map_or(Hint::Unknown, |text| Hint::Written(text.to_string()))
    }

    /// The hint of a value; `known` gives the hint of the binding an identifier reads.
    pub fn value(&self, node: u32, known: Known) -> Hint {
        let view = self.view;
        let (core, unwrapped, awaited) = self.peel(node);
        if let Some(guard) = self.guard(core, known) {
            return guard;
        }
        if unwrapped {
            return Hint::Unknown;
        }
        match view.kind(core) {
            "call_expression" => self.call(core, awaited),
            _ if awaited => Hint::Unknown,
            "struct_expression" => {
                view.field(core, "name").map_or(Hint::Unknown, |name| self.written(name))
            }
            "macro_invocation" => self.macro_type(core),
            "identifier" => match known(core) {
                Hint::Unknown => {
                    let ty = self.statics.get(view.text(core));
                    ty.map_or(Hint::Unknown, |ty| self.written(*ty))
                }
                hint => hint,
            },
            "field_expression" => self.field_type(core, known),
            "reference_expression" => {
                match view.field(core, "value").map(|inner| self.value(inner, known)) {
                    Some(Hint::Written(text)) => Hint::Written(format!("&{text}")),
                    _ => Hint::Unknown,
                }
            }
            _ => Hint::Unknown,
        }
    }

    /// The guard a call returns: a lock or borrow method on a value whose written type it fits.
    pub fn guard(&self, call: u32, known: Known) -> Option<Hint> {
        let view = self.view;
        if view.kind(call) != "call_expression" {
            return None;
        }
        let method = callee(view, call)?;
        let Hint::Written(of) = self.value(receiver(view, call)?, known) else { return None };
        let name = base(&of);
        let found = GUARD_METHODS.iter().find(|(called, ty, _)| *called == method && *ty == name);
        let guard = found.map(|(_, _, guard)| *guard)?;
        Some(Hint::Guard(guard, of))
    }

    /// The value under parentheses, `?`, `.await` and `unwrap`-like calls, with whether it was
    /// unwrapped and whether it was awaited.
    fn peel(&self, node: u32) -> (u32, bool, bool) {
        let view = self.view;
        let (mut at, mut unwrapped, mut awaited) = (node, false, false);
        loop {
            let first = view.children(at).first().copied();
            let inner = match view.kind(at) {
                "parenthesized_expression" => first,
                "try_expression" => {
                    unwrapped = true;
                    first
                }
                "await_expression" => {
                    awaited = true;
                    first
                }
                "call_expression" if unwraps(view, at) => {
                    unwrapped = true;
                    receiver(view, at)
                }
                _ => None,
            };
            match inner {
                Some(inner) => at = inner,
                None => return (at, unwrapped, awaited),
            }
        }
    }

    /// The type a call returns: the declared return type of a function of the file it calls (an
    /// `async fn` only when awaited), else the type a constructor is called on.
    fn call(&self, call: u32, awaited: bool) -> Hint {
        let view = self.view;
        let Some(function) = view.field(call, "function") else { return Hint::Unknown };
        if let Some(item) = self.called(call, function) {
            if super::context::is_async(view, item) != awaited {
                return Hint::Unknown;
            }
            return view.field(item, "return_type").map_or(Hint::Unknown, |ty| self.written(ty));
        }
        if awaited {
            return Hint::Unknown;
        }
        self.constructed(function)
    }

    /// The one function of the file a call calls: `f(..)` a free function, `Self::f(..)`,
    /// `Type::f(..)` or `self.f(..)` a method of that type.
    fn called(&self, call: u32, function: u32) -> Option<u32> {
        let view = self.view;
        let value = view.field(function, "value");
        let self_value = value.is_some_and(|value| view.kind(value) == "self");
        let (name, owner) = match view.kind(function) {
            "identifier" => (view.text(function), None),
            "scoped_identifier" => {
                let path = view.field(function, "path")?;
                let path = view.text(path);
                let owner = if path == "Self" { self.impl_type(call)? } else { path };
                (view.text(view.field(function, "name")?), Some(base(owner)))
            }
            "field_expression" if self_value => {
                (view.text(view.field(function, "field")?), Some(base(self.impl_type(call)?)))
            }
            _ => return None,
        };
        let candidates = self.functions.get(name)?.iter().copied();
        let owned = |item: &u32| self.impl_type(*item).map(base) == owner;
        let found: Vec<u32> = candidates.filter(owned).collect();
        (found.len() == 1).then(|| found[0])
    }

    /// The type `Type::new(..)`-like calls name: the path of an associated constructor whose
    /// last segment is a type's name.
    fn constructed(&self, function: u32) -> Hint {
        let view = self.view;
        let scoped = view.kind(function) == "scoped_identifier";
        let parts = scoped.then(|| (view.field(function, "path"), view.field(function, "name")));
        let Some((Some(path), Some(name))) = parts else { return Hint::Unknown };
        let typed = base(view.text(path)).starts_with(char::is_uppercase);
        if !typed || !CONSTRUCTORS.contains(&view.text(name)) {
            return Hint::Unknown;
        }
        self.written(path)
    }

    fn macro_type(&self, node: u32) -> Hint {
        let view = self.view;
        let Some(name) = view.field(node, "macro").map(|name| base(view.text(name))) else {
            return Hint::Unknown;
        };
        match MACROS.iter().find(|(called, _)| *called == name) {
            Some((_, ty)) => Hint::Written(ty.to_string()),
            None if name.ends_with("span") => Hint::Written(SPAN.to_string()),
            None => Hint::Unknown,
        }
    }

    /// The declared type of `value.field`, for a struct of the file.
    fn field_type(&self, node: u32, known: Known) -> Hint {
        let view = self.view;
        let parts = (view.field(node, "value"), view.field(node, "field"));
        let (Some(value), Some(field)) = parts else { return Hint::Unknown };
        let owner = match view.kind(value) {
            "self" => self.impl_type(node).map(str::to_string),
            _ => match self.value(value, known) {
                Hint::Written(text) => Some(text),
                _ => None,
            },
        };
        let ty = owner.and_then(|owner| self.declared_field(base(&owner), view.text(field)));
        ty.map_or(Hint::Unknown, |ty| self.written(ty))
    }

    /// The type node of a field of a struct of the file, named or by position. SEAM: structs of
    /// other files of the crate come through the crate model (#3986, PR #4031).
    fn declared_field(&self, owner: &str, field: &str) -> Option<u32> {
        let view = self.view;
        let body = view.field(*self.structs.get(owner)?, "body")?;
        let members = view.children(body).iter().copied();
        if view.kind(body) == "field_declaration_list" {
            let name = |member: u32| view.field(member, "name").map(|name| view.text(name));
            let named = |member: &u32| name(*member) == Some(field);
            return members.filter(named).find_map(|member| view.field(member, "type"));
        }
        let index: usize = field.parse().ok()?;
        members.filter(|member| view.nodes[*member as usize].field == Some("type")).nth(index)
    }

    /// The written type of the `impl` around a node.
    fn impl_type(&self, node: u32) -> Option<&'f str> {
        let view = self.view;
        let mut at = view.parent(node);
        while let Some(outer) = at {
            if view.kind(outer) == "impl_item" {
                return view.field(outer, "type").map(|ty| view.text(ty));
            }
            at = view.parent(outer);
        }
        None
    }
}
