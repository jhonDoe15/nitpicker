//! What the project says its records look like.
pub mod classes;
pub mod mongoose;
pub mod prisma;
pub mod tables;

use super::value::Library;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Default)]
pub struct Column {
    pub name: String,
    /// Left out of queries unless asked for.
    pub hidden: bool,
    /// Marked `@Exclude()`.
    pub excluded: bool,
}

#[derive(Clone)]
pub struct Relation {
    pub field: String,
    pub target: String,
    pub many: bool,
}

#[derive(Clone)]
pub struct Model {
    pub name: String,
    pub library: Library,
    pub columns: Vec<Column>,
    pub relations: HashMap<String, Relation>,
    /// What the `transform` of `toObject` leaves out.
    pub stripped: Vec<String>,
    /// What a `post('save')` hook empties in the row that was saved.
    pub blanked: Vec<String>,
    /// What writing a row of it leaves out.
    pub unwritten: Vec<String>,
    /// Something that cannot be read may take any column out of an answer.
    pub opaque: bool,
}

impl Model {
    pub fn new(name: &str, library: Library) -> Model {
        Model {
            name: name.to_string(),
            library,
            columns: Vec::new(),
            relations: HashMap::new(),
            stripped: Vec::new(),
            blanked: Vec::new(),
            unwritten: Vec::new(),
            opaque: false,
        }
    }

    pub fn secrets(&self) -> Vec<&Column> {
        let names = self.columns.iter().map(|column| column.name.as_str());
        self.columns
            .iter()
            .filter(|column| super::names::is_secret(&column.name, &self.name, names.clone()))
            .collect()
    }

    pub fn relation(&self, field: &str) -> Option<&Relation> {
        self.relations.get(field)
    }

    /// Adds a relation, unless the field has one.
    pub fn relate(&mut self, relation: Relation) {
        self.relations.entry(relation.field.clone()).or_insert(relation);
    }
}

/// The models of a project by name. A table of Drizzle is known by the name of its variable.
#[derive(Default)]
pub struct Models {
    all: Vec<Model>,
    /// The libraries whose rows something that cannot be read may strip.
    pub unreadable: Vec<Library>,
}

impl Models {
    /// Two apps of a repository may each declare a model of one name: only the columns of both are certain.
    pub fn add(&mut self, mut model: Model) {
        model.opaque |= self.unreadable.contains(&model.library);
        let known = self
            .all
            .iter()
            .find(|known| known.name == model.name && known.library == model.library);
        if let Some(known) = known.filter(|known| !known.columns.is_empty() && !model.columns.is_empty()) {
            let shared: HashSet<&str> = known.columns.iter().map(|column| column.name.as_str()).collect();
            model.columns.retain(|column| shared.contains(column.name.as_str()));
        }
        self.all
            .retain(|known| known.name != model.name || known.library != model.library);
        self.all.push(model);
    }

    pub fn find(&self, library: Library, name: &str) -> Option<&Model> {
        self.all
            .iter()
            .find(|model| model.library == library && model.name.eq_ignore_ascii_case(name))
    }

    pub fn find_mut(&mut self, library: Library, name: &str) -> Option<&mut Model> {
        self.all
            .iter_mut()
            .find(|model| model.library == library && model.name.eq_ignore_ascii_case(name))
    }

    pub fn all(&self) -> &[Model] {
        &self.all
    }
}
