//! `relations/prisma-relations.mts`: the unique keys of the model in a relation list, as the Prisma schemas in the
//! folders above the file state them.
use crate::typescript::rules::contracts::prisma::schemas_for;
use crate::typescript::rules::io_loops::batch::orm::prisma::{PrismaField, PrismaSchema, parse_schema};
use crate::typescript::rules::support::declared::Answers;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

type ReadSchema = Option<Arc<PrismaSchema>>;

static SCHEMAS: LazyLock<Answers<PathBuf, ReadSchema>> = LazyLock::new(Answers::default);

/// The fields of a list that its parent row fixes, and the unique keys of the listed model.
pub struct RelationKeys {
    pub fixed: Vec<String>,
    pub keys: Vec<Vec<String>>,
}

fn schema_of<'p>(schemas: &'p [Arc<PrismaSchema>], model: &str) -> Option<&'p PrismaSchema> {
    schemas
        .iter()
        .map(Arc::as_ref)
        .find(|schema| schema.models.contains_key(model))
}

fn model_name(delegate: &str) -> String {
    let mut letters = delegate.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

/// `listedAt`: the relation field that `path` leads to, and the model that has it.
fn listed_at<'p>(
    schemas: &'p [Arc<PrismaSchema>],
    delegate: &str,
    path: &[String],
) -> Option<(String, &'p PrismaField)> {
    let mut parent = model_name(delegate);
    let (last, before) = path.split_last()?;
    let field = |model: &str, name: &String| schema_of(schemas, model)?.models.get(model)?.get(name);
    for name in before {
        parent = field(&parent, name)?.kind.clone();
    }
    let listed = field(&parent, last)?;
    Some((parent, listed))
}

fn keys_of(schema: &PrismaSchema, model: &str) -> Vec<Vec<String>> {
    let fields = schema.models.get(model).into_iter().flatten();
    let single = fields
        .filter(|(_, field)| field.id || field.unique)
        .map(|(name, _)| vec![name.clone()]);
    single
        .chain(schema.unique_keys.get(model).cloned().unwrap_or_default())
        .collect()
}

/// `relationKeys`.
pub fn relation_keys(file: &Path, delegate: &str, path: &[String]) -> Option<RelationKeys> {
    let found = schemas_for(&file.to_string_lossy(), None);
    let schemas: Vec<Arc<PrismaSchema>> = found
        .into_iter()
        .filter_map(|schema| SCHEMAS.answer(schema.clone(), || parse_schema(&schema).map(Arc::new)))
        .collect();
    let (parent, listed) = listed_at(&schemas, delegate, path)?;
    let schema = schema_of(&schemas, &listed.kind)?;
    let points_back = |field: &&PrismaField| field.kind == parent && field.relation.name == listed.relation.name;
    let back: Vec<&PrismaField> = schema.models.get(&listed.kind)?.values().filter(points_back).collect();
    let fixed = if let [only] = back.as_slice() {
        only.relation.fields.clone()
    } else {
        Vec::new()
    };
    Some(RelationKeys {
        fixed,
        keys: keys_of(schema, &listed.kind),
    })
}
