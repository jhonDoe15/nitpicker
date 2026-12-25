//! The files that one file leads to, each read once, and what their names stand for.
pub mod at;
pub mod index;
pub mod names;
pub mod users;
mod workspace;

use super::known::things::Thing;
use super::wait::helper::Helper;
use super::wait::names_package;
use super::wait::timer::Timer;
use super::work::deeds::Deeds;
use crate::typescript::resolve::side_parsed_in;
use crate::typescript::support::nodes::Nodes;
use at::{At, File};
use index::Index;
use names::Value;
use oxc_allocator::Allocator;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use users::Users;

/// The most files that one checked file may lead to.
const MAX_FILES: usize = 200;
/// The most files, and bytes of them, that are kept for the files checked after one another.
const MAX_KEPT: usize = 2_000;
const MAX_KEPT_TEXT: usize = 16_000_000;
const MAX_STEPS: usize = 4_000_000;
/// A longer file is a bundle, which nobody edits.
const MAX_TEXT: usize = 400_000;

/// Parsed files, for one or more files that are checked.
pub struct Shelf<'b> {
    allocator: &'b Allocator,
    slots: Vec<OnceCell<File<'b>>>,
    places: RefCell<HashMap<PathBuf, Option<usize>>>,
    used: Cell<usize>,
    text: Cell<usize>,
}

impl<'b> Shelf<'b> {
    pub fn new(allocator: &'b Allocator) -> Shelf<'b> {
        let slots = (0..MAX_KEPT + MAX_FILES).map(|_| OnceCell::new()).collect();
        Shelf {
            allocator,
            slots,
            places: RefCell::default(),
            used: Cell::new(0),
            text: Cell::new(0),
        }
    }

    /// Whether another file can be checked with it.
    pub fn has_room(&self) -> bool {
        self.used.get() < MAX_KEPT && self.text.get() < MAX_KEPT_TEXT
    }

    fn read(&self, path: &Path, number: usize) -> Option<File<'b>> {
        let text = written(path)?;
        let shown = self.allocator.alloc_str(&path.to_string_lossy());
        let parsed = side_parsed_in(self.allocator, shown, self.allocator.alloc_str(&text))?;
        self.text.set(self.text.get() + text.len());
        let (nodes, names_package) = (Nodes::of(parsed.program), names_package(&text));
        Some(File {
            number,
            path: path.to_path_buf(),
            parsed,
            nodes,
            names_package,
        })
    }
}

/// The text of a file that somebody wrote by hand.
pub fn written(path: &Path) -> Option<String> {
    crate::engine::source::read_text(path).filter(|text| text.len() < MAX_TEXT)
}

trait Files<'w> {
    fn file(&'w self, path: &Path) -> Option<&'w File<'w>>;
}

impl<'w, 'b: 'w> Files<'w> for Shelf<'b> {
    fn file(&'w self, path: &Path) -> Option<&'w File<'w>> {
        if let Some(known) = self.places.borrow().get(path) {
            return known
                .and_then(|number| self.slots[number].get())
                .map(|file| file as &File<'w>);
        }
        let number = self.used.get();
        let read = self
            .slots
            .get(number)
            .and_then(|slot| self.read(path, number).map(|file| slot.get_or_init(|| file)));
        self.used.set(number + usize::from(read.is_some()));
        self.places
            .borrow_mut()
            .insert(path.to_path_buf(), read.map(|_| number));
        read.map(|file| file as &File<'w>)
    }
}

type Memo<K, V> = RefCell<HashMap<K, V>>;
type Place = (usize, usize);

/// What is known while one file is checked. Every answer is kept, and the steps are counted: a file that asks too much
/// is given up on.
pub struct World<'w> {
    files: &'w dyn Files<'w>,
    pub index: &'w Index,
    /// The files that this one led to.
    opened: RefCell<HashSet<usize>>,
    steps: Cell<usize>,
    values: Memo<Place, Value<'w>>,
    exports: Memo<(usize, String), Option<Value<'w>>>,
    pub things: Memo<Place, Option<Thing<'w>>>,
    pub timers: Memo<Place, Option<Timer<'w>>>,
    pub users: Memo<Place, Rc<Users<'w>>>,
    properties: Memo<(Place, String), Option<At<'w>>>,
    shown: Memo<Place, bool>,
    pub helpers: Memo<Place, Option<Rc<Helper<'w>>>>,
    pub deeds: Memo<(Place, Vec<Option<Thing<'w>>>), Rc<Deeds<'w>>>,
    /// What the parameters of the function being read are known to be from its call.
    pub given: RefCell<Vec<(At<'w>, Thing<'w>)>>,
}

impl<'w> World<'w> {
    pub fn new(shelf: &'w Shelf<'_>, index: &'w Index) -> World<'w> {
        World {
            files: shelf,
            index,
            opened: RefCell::default(),
            steps: Cell::new(0),
            values: RefCell::default(),
            exports: RefCell::default(),
            things: RefCell::default(),
            timers: RefCell::default(),
            users: RefCell::default(),
            properties: RefCell::default(),
            shown: RefCell::default(),
            helpers: RefCell::default(),
            deeds: RefCell::default(),
            given: RefCell::default(),
        }
    }

    pub fn file(&self, path: &Path) -> Option<&'w File<'w>> {
        let file = self.files.file(path)?;
        let mut opened = self.opened.borrow_mut();
        (opened.contains(&file.number) || opened.len() < MAX_FILES && opened.insert(file.number)).then_some(file)
    }

    /// Counts work. False once the file has asked too much.
    pub fn step(&self, count: usize) -> bool {
        self.steps.set(self.steps.get() + count);
        !self.is_spent()
    }

    pub fn is_spent(&self) -> bool {
        self.steps.get() > MAX_STEPS
    }
}
