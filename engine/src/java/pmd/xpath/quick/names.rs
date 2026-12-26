use crate::java::pmd::xpath::value::Own;
use rustc_hash::FxHashMap;
use std::cell::RefCell;
use std::fmt;
use std::ops::Deref;
use std::sync::PoisonError;
use std::sync::{Arc, LazyLock, RwLock};

static NUMBERS: LazyLock<RwLock<FxHashMap<String, u32>>> = LazyLock::new(Default::default);

thread_local! {
    static KNOWN: RefCell<FxHashMap<(usize, usize), u32>> = RefCell::new(FxHashMap::default());
}

fn known(name: &str) -> Option<u32> {
    NUMBERS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(name)
        .copied()
}

fn number(name: &str) -> u32 {
    if let Some(known) = known(name) {
        return known;
    }
    let mut numbers = NUMBERS.write().unwrap_or_else(PoisonError::into_inner);
    let next = numbers.len() as u32;
    *numbers.entry(name.to_string()).or_insert(next)
}

fn number_of_literal(name: &'static str) -> u32 {
    let place = (name.as_ptr() as usize, name.len());
    KNOWN.with(|known| *known.borrow_mut().entry(place).or_insert_with(|| number(name)))
}

#[derive(Clone, PartialEq)]
pub struct Name {
    pub text: Own<str>,
    pub number: u32,
}

impl Name {
    pub fn new(text: &str) -> Name {
        Name {
            text: Own(Arc::from(text)),
            number: number(text),
        }
    }
}

impl fmt::Debug for Name {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        fmt::Debug::fmt(&self.text, out)
    }
}

impl Deref for Name {
    type Target = str;
    fn deref(&self) -> &str {
        &self.text
    }
}

impl AsRef<str> for Name {
    fn as_ref(&self) -> &str {
        &self.text
    }
}

#[derive(Default)]
pub struct Named {
    lists: Vec<Vec<u32>>,
}

impl Named {
    pub fn of(names: impl Iterator<Item = &'static str>) -> (Named, Vec<u32>) {
        let mut lists: Vec<Vec<u32>> = Vec::new();
        let mut numbers = Vec::with_capacity(names.size_hint().0);
        for (id, name) in names.enumerate() {
            let number = number_of_literal(name);
            if lists.len() <= number as usize {
                lists.resize_with(number as usize + 1, Vec::new);
            }
            lists[number as usize].push(id as u32);
            numbers.push(number);
        }
        (Named { lists }, numbers)
    }

    pub fn numbered(&self, number: u32) -> &[u32] {
        self.lists.get(number as usize).map_or_default(Vec::as_slice)
    }

    pub fn get(&self, name: &str) -> Option<&Vec<u32>> {
        self.lists.get(known(name)? as usize).filter(|list| !list.is_empty())
    }
}
