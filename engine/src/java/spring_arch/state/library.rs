//! `state/Library.java`: which library calls write into their receiver (mutators), hand out what their receiver holds
//! (accessors), return their argument (identities) or read the current request (sources). ArchRules loads the
//! receiver's class from its class path; the engine asks the type index over the same class path and the JDK.
//! A class the JVM cannot load because a supertype it reaches is missing from the class path is unknown to ArchRules
//! (`NoClassDefFoundError`), and so to the engine.
use super::super::Classes;
use super::flow::{Flow, Ids};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

const KEYED_MUTATORS: [&str; 9] = [
    "put",
    "putAll",
    "putIfAbsent",
    "compute",
    "computeIfAbsent",
    "computeIfPresent",
    "merge",
    "replace",
    "setProperty",
];
const MAP_MUTATORS: [&str; 15] = [
    "put",
    "putAll",
    "putIfAbsent",
    "compute",
    "computeIfAbsent",
    "computeIfPresent",
    "merge",
    "replace",
    "replaceAll",
    "setProperty",
    "add",
    "addAll",
    "addIfAbsent",
    "set",
    "setAll",
];
const TEXT_MUTATORS: [&str; 5] = ["append", "insert", "replace", "setCharAt", "appendCodePoint"];
const COLLECTION_MUTATORS: [&str; 16] = [
    "add",
    "addAll",
    "addFirst",
    "addLast",
    "offer",
    "offerFirst",
    "offerLast",
    "push",
    "set",
    "put",
    "replaceAll",
    "addElement",
    "insertElementAt",
    "setElementAt",
    "transfer",
    "tryTransfer",
];
const REFERENCE_MUTATORS: [&str; 19] = [
    "set",
    "lazySet",
    "setPlain",
    "setOpaque",
    "setRelease",
    "getAndSet",
    "compareAndSet",
    "compareAndExchange",
    "compareAndExchangeAcquire",
    "compareAndExchangeRelease",
    "weakCompareAndSet",
    "weakCompareAndSetPlain",
    "weakCompareAndSetVolatile",
    "weakCompareAndSetAcquire",
    "weakCompareAndSetRelease",
    "updateAndGet",
    "getAndUpdate",
    "accumulateAndGet",
    "getAndAccumulate",
];
const MAP_ACCESSORS: [&str; 16] = [
    "get",
    "getOrDefault",
    "computeIfAbsent",
    "computeIfPresent",
    "compute",
    "merge",
    "values",
    "keySet",
    "entrySet",
    "firstEntry",
    "lastEntry",
    "floorEntry",
    "ceilingEntry",
    "headMap",
    "tailMap",
    "subMap",
];
const COLLECTION_ACCESSORS: [&str; 17] = [
    "get",
    "iterator",
    "listIterator",
    "getFirst",
    "getLast",
    "peek",
    "peekFirst",
    "peekLast",
    "element",
    "first",
    "last",
    "subList",
    "floor",
    "ceiling",
    "headSet",
    "tailSet",
    "subSet",
];
const REFERENCE_ACCESSORS: [&str; 4] = ["get", "getPlain", "getAcquire", "getOpaque"];
const STATIC_TARGETS: [(&str, usize); 4] = [
    ("java/util/Collections.addAll", 0),
    ("java/lang/System.arraycopy", 2),
    ("java/util/Arrays.fill", 0),
    ("java/util/Arrays.setAll", 0),
];
const IDENTITIES: [&str; 3] = [
    "java/util/Objects.requireNonNull",
    "java/util/Objects.requireNonNullElse",
    "java/util/Objects.requireNonNullElseGet",
];
const SOURCES: [(&str, &[&str]); 3] = [
    (
        "org/springframework/web/context/request/RequestContextHolder",
        &["getRequestAttributes", "currentRequestAttributes"],
    ),
    (
        "org/springframework/security/core/context/SecurityContextHolder",
        &["getContext"],
    ),
    (
        "org/springframework/security/core/context/ReactiveSecurityContextHolder",
        &["getContext"],
    ),
];
const REQUEST_TYPES: [&str; 7] = [
    "jakarta.servlet.ServletRequest",
    "javax.servlet.ServletRequest",
    "org.springframework.web.context.request.WebRequest",
    "org.springframework.http.server.ServerHttpRequest",
    "org.springframework.web.server.ServerWebExchange",
    "org.springframework.web.servlet.function.ServerRequest",
    "org.springframework.web.reactive.function.server.ServerRequest",
];

/// What a receiver class is, from the library types the lists above name.
#[derive(Clone, Copy, Default)]
struct Kinds {
    map: bool,
    collection: bool,
    reference: bool,
    entry: bool,
    list_iterator: bool,
    iterator: bool,
    text: bool,
    request: bool,
}

pub struct Library<'a> {
    pub classes: &'a Classes,
    kinds: RefCell<HashMap<String, Kinds>>,
    loadable: RefCell<HashMap<String, bool>>,
}

impl<'a> Library<'a> {
    pub fn new(classes: &'a Classes) -> Library<'a> {
        Library {
            classes,
            kinds: RefCell::default(),
            loadable: RefCell::default(),
        }
    }

    /// `Class.forName` succeeds: the class and every superclass and interface it reaches are on the class path.
    fn loadable(&self, name: &str) -> bool {
        if let Some(found) = self.loadable.borrow().get(name) {
            return *found;
        }
        let mut pending = vec![name.to_string()];
        let mut seen = HashSet::new();
        let mut found = true;
        while let Some(current) = pending.pop() {
            if !seen.insert(current.clone()) {
                continue;
            }
            let Some(class) = self.classes.class(&current) else {
                found = false;
                break;
            };
            pending.extend(class.superclass.iter().chain(&class.interfaces).cloned());
        }
        self.loadable.borrow_mut().insert(name.to_string(), found);
        found
    }

    /// The kinds of a class by its binary name with dots.
    fn kinds(&self, name: &str) -> Kinds {
        if let Some(found) = self.kinds.borrow().get(name) {
            return *found;
        }
        let loaded = self.loadable(name);
        let is = |kind: &str| loaded && self.classes.assignable(name, kind);
        let found = Kinds {
            map: is("java.util.Map"),
            collection: is("java.util.Collection"),
            reference: is("java.util.concurrent.atomic.AtomicReference")
                || is("java.util.concurrent.atomic.AtomicReferenceArray"),
            entry: is("java.util.Map$Entry"),
            list_iterator: is("java.util.ListIterator"),
            iterator: is("java.util.Iterator"),
            text: is("java.lang.StringBuilder") || is("java.lang.StringBuffer"),
            request: REQUEST_TYPES
                .iter()
                .any(|request| self.loadable(request) && is(request)),
        };
        self.kinds.borrow_mut().insert(name.to_string(), found);
        found
    }

    fn of_internal(&self, owner: &str) -> Kinds {
        self.kinds(&owner.replace('/', "."))
    }

    pub fn is_mutator(&self, owner: &str, name: &str) -> bool {
        let kinds = self.of_internal(owner);
        (kinds.map && MAP_MUTATORS.contains(&name))
            || (kinds.collection && COLLECTION_MUTATORS.contains(&name))
            || (kinds.reference && REFERENCE_MUTATORS.contains(&name))
            || (kinds.entry && name == "setValue")
            || (kinds.list_iterator && (name == "set" || name == "add"))
            || (kinds.text && TEXT_MUTATORS.contains(&name))
    }

    /// `keyOf`: what the key of a keyed map write carries (for `putAll`, the whole map it copies).
    pub fn key_of(&self, owner: &str, name: &str, values: &[Flow]) -> Ids {
        match values.get(1) {
            Some(key) if self.of_internal(owner).map && KEYED_MUTATORS.contains(&name) => key.taint().clone(),
            _ => Ids::new(),
        }
    }

    pub fn static_target(&self, owner: &str, name: &str) -> Option<usize> {
        let key = format!("{owner}.{name}");
        STATIC_TARGETS
            .iter()
            .find(|(found, _)| *found == key)
            .map(|(_, target)| *target)
    }

    pub fn is_identity(&self, owner: &str, name: &str) -> bool {
        IDENTITIES.contains(&format!("{owner}.{name}").as_str())
    }

    pub fn is_accessor(&self, owner: &str, name: &str) -> bool {
        let kinds = self.of_internal(owner);
        (kinds.map && MAP_ACCESSORS.contains(&name))
            || (kinds.collection && COLLECTION_ACCESSORS.contains(&name))
            || (kinds.reference && REFERENCE_ACCESSORS.contains(&name))
            || (kinds.iterator && name == "next")
            || (kinds.entry && name == "getValue")
    }

    /// `source`: the request data a static call reads, as `Holder.method()`.
    pub fn source(&self, owner: &str, name: &str) -> Option<String> {
        let (_, names) = SOURCES.iter().find(|(found, _)| *found == owner)?;
        names
            .contains(&name)
            .then(|| format!("{}.{name}()", owner.rsplit('/').next().unwrap_or(owner)))
    }

    /// `isRequest`, by the binary class name with dots.
    pub fn is_request(&self, class_name: &str) -> bool {
        self.kinds(class_name).request
    }
}
