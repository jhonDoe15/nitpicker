//! The models of a project: the fields their schemas name, and what about them the files do not show.
pub mod changes;
pub mod classes;
pub mod hidden;
pub mod schema;
pub mod sequelize;

use super::values::{At, Library};
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Clone, Debug)]
pub enum Field {
    Leaf,
    /// Anything may stand inside, and a change to it is a change to a plain object.
    Free,
    Map,
    Nested(Fields),
    /// A subdocument with the schema at this place of the list.
    Sub(usize),
    List(Box<Field>),
    Ref(String),
    Association {
        model: usize,
        many: bool,
    },
    /// A name that the model handles without storing it.
    Virtual,
}

pub type Fields = BTreeMap<String, Field>;

/// One schema, or the columns of one model.
#[derive(Default)]
pub struct Shape {
    pub fields: Fields,
    pub timestamps: Vec<String>,
    /// A plugin may hide any field or add one.
    pub open_all: bool,
    /// It may have more fields than the files show.
    pub open_fields: bool,
    /// Whether an `init`, a `define` or a column decorator gave the columns.
    pub columns_known: bool,
    /// `strict: false`.
    pub loose: bool,
    /// A hook or method of the model is a function that the files do not show, so it may read anything.
    pub hooks_unread: bool,
    /// `versionKey: false`.
    pub no_version: bool,
    /// The primary key has another name than `id`.
    pub no_id: bool,
    pub lean: bool,
    /// Left out of queries unless asked for.
    pub unselected: BTreeSet<String>,
    /// Left out of every answer.
    pub unsent: BTreeSet<String>,
    pub all_unsent: bool,
    /// Columns left out by named scopes.
    pub scopes: HashMap<String, BTreeSet<String>>,
    /// The files that define or extend it.
    pub files: BTreeSet<usize>,
}

pub struct Model {
    pub name: String,
    pub library: Library,
    /// It is from `@sequelize/core`.
    pub core: bool,
    pub shape: usize,
}

/// The names that may stand on a row without being a field of the schema.
const LIBRARY: [&str; 22] = [
    "_id",
    "__v",
    "id",
    "isNew",
    "errors",
    "isNewRecord",
    "dataValues",
    "_doc",
    "_previousDataValues",
    "_options",
    "sequelize",
    "where",
    "validators",
    "db",
    "collection",
    "schema",
    "increment",
    "save",
    "toJSON",
    "toObject",
    "set",
    "get",
];

impl Model {
    pub fn kind(&self) -> &'static str {
        match self.library {
            Library::Mongoose => "Mongoose document",
            Library::Sequelize => "Sequelize instance",
        }
    }

    pub fn behaviour(&self, what: &str) -> String {
        let library = match (self.library, self.core) {
            (Library::Mongoose, _) => "mongoose",
            (Library::Sequelize, false) => "sequelize",
            (Library::Sequelize, true) => "sequelize-core",
        };
        format!("{library}/{what}")
    }
}

#[derive(Default)]
pub struct World {
    pub shapes: Vec<Shape>,
    pub models: Vec<Model>,
    /// The schema made at a place.
    pub schema_at: HashMap<At, usize>,
    /// The model made at a place.
    pub model_at: HashMap<At, usize>,
    /// Columns that every row of the connection made at a place leaves plain.
    pub global_unsent: BTreeSet<String>,
    pub all_global_unsent: bool,
    pub global_plugin: bool,
    /// `mongoose.set('strict', false)`.
    pub loose: bool,
    /// An association that cannot be resolved may add a foreign key to any model.
    pub unknown_keys: bool,
    pub given_keys: BTreeSet<String>,
    /// The connection switches timestamps off for every model.
    pub no_timestamps: bool,
}

impl World {
    pub fn add_shape(&mut self, shape: Shape) -> usize {
        self.shapes.push(shape);
        self.shapes.len() - 1
    }

    pub fn add_model(&mut self, model: Model) -> usize {
        self.models.push(model);
        self.models.len() - 1
    }

    /// Whether an association that is not followed may have made this column.
    pub fn may_be_a_key(&self, name: &str) -> bool {
        self.given_keys.contains(name) || self.unknown_keys && name.to_lowercase().ends_with("id")
    }

    pub fn shape(&self, model: usize) -> &Shape {
        &self.shapes[self.models[model].shape]
    }

    /// The one model with this name.
    pub fn named(&self, name: &str, library: Option<Library>) -> Option<usize> {
        let mut found = self
            .models
            .iter()
            .enumerate()
            .filter(|(_, model)| model.name == name && library.is_none_or(|library| model.library == library));
        let first = found.next()?.0;
        found.next().is_none().then_some(first)
    }

    /// The fields at a path of a model, with how they are stored there.
    pub fn at(&self, model: usize, path: &[String]) -> Option<Inside<'_>> {
        let mut fields = &self.shape(model).fields;
        let mut rest = path;
        while let Some((name, after)) = rest.split_first() {
            match unlisted(fields.get(name)?) {
                Field::Nested(inner) => fields = inner,
                Field::Sub(shape) => fields = &self.shapes[*shape].fields,
                Field::Map if after.is_empty() => return Some(Inside::Map),
                _ => return None,
            }
            rest = after;
        }
        Some(Inside::Fields(fields))
    }

    /// Whether the library stores this name by itself.
    pub fn is_own(&self, model: usize, name: &str) -> bool {
        let shape = self.shape(model);
        let sequelize = self.models[model].library == Library::Sequelize;
        let timestamp = !(sequelize && self.no_timestamps) && shape.timestamps.iter().any(|found| found == name);
        timestamp
            || if sequelize {
                name == "id" && !shape.no_id
            } else {
                name == "_id" || name == "__v" && !shape.no_version
            }
    }

    /// Whether a value put under this name is, or may be, of use to the library.
    pub fn is_reserved(name: &str) -> bool {
        name.starts_with('$') || LIBRARY.contains(&name)
    }
}

pub enum Inside<'w> {
    Fields(&'w Fields),
    Map,
}

fn unlisted(field: &Field) -> &Field {
    match field {
        Field::List(inner) => unlisted(inner),
        field => field,
    }
}
