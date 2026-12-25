use super::super::eval::Eval;
use super::types::{holds_moments, stored};
use super::{Column, simple};
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::descriptor::object_name;
use crate::java::effects::jpa::entities::element_type;
use crate::java::effects::lost_update::data::entities::Tables;
use crate::java::spotbugs::words;
use rustc_hash::FxHashMap;
use std::cell::RefCell;
use std::sync::Arc;

pub struct Names<'a> {
    tables: Tables<'a>,
    classes: RefCell<FxHashMap<String, Option<Arc<str>>>>,
}

pub fn plain(name: &str) -> String {
    let last = name.rsplit('.').next().unwrap_or(name);
    last.chars()
        .filter(|letter| letter.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

impl<'a> Names<'a> {
    pub fn new(eval: &Eval<'a>) -> Names<'a> {
        let tables = Tables {
            index: &eval.program.index,
            ids: RefCell::default(),
            lineages: RefCell::default(),
        };
        Names {
            tables,
            classes: RefCell::default(),
        }
    }

    pub fn table(&self, eval: &Eval, table: &str) -> Option<Arc<str>> {
        let key = plain(table);
        if let Some(known) = self.classes.borrow().get(&key) {
            return known.clone();
        }
        let classes = eval.program.index.project_classes();
        let named = classes
            .iter()
            .filter(|class| stored(class) && self.tables.is_table(&class.class.name, table));
        let mut found: Vec<Arc<str>> = named.map(|class| class.class.name.clone()).collect();
        if found.is_empty() {
            let same = classes.iter().filter(|class| plain(simple(&class.class.name)) == key);
            found.extend(same.map(|class| class.class.name.clone()));
        }
        let only = if let [only] = &found[..] {
            Some(only.clone())
        } else {
            None
        };
        self.classes.borrow_mut().insert(key, only.clone());
        only
    }

    pub fn is_named(&self, class: &str, table: &str) -> bool {
        self.tables.is_table(class, table)
    }

    pub fn property(&self, eval: &Eval, class: &Arc<str>, name: &str) -> Option<Column> {
        let own = eval.lineage(class);
        let fields = own
            .iter()
            .flat_map(|loaded| &loaded.class.fields)
            .filter(|field| field.access & ACC_STATIC == 0);
        let mut found: Vec<_> = fields.filter(|field| plain(&field.name) == plain(name)).collect();
        found.truncate(1);
        found.first().map(|field| Column::of(class, &field.name))
    }

    pub fn stored_as(&self, eval: &Eval, class: &Arc<str>, column: &str) -> Option<Column> {
        let own = eval.lineage(class);
        let fields = own
            .iter()
            .flat_map(|loaded| &loaded.class.fields)
            .filter(|field| holds_moments(&field.desc));
        let mut named = fields.filter(|field| self.tables.column(class, &field.name) == plain(column));
        named.next().map(|field| Column::of(class, &field.name))
    }

    pub fn inside(&self, eval: &Eval, class: &Arc<str>, name: &str) -> Option<Arc<str>> {
        let column = self.property(eval, class, name)?;
        let element = eval.ask_field(class, &column.name, |_, field| {
            element_type(field.signature.as_deref()).or_else(|| object_name(&field.desc).map(String::from))
        });
        element
            .flatten()
            .filter(|name| eval.program.index.is_project(name))
            .map(Arc::from)
    }

    pub fn path(&self, eval: &Eval, class: &Arc<str>, path: &[&str]) -> Option<Column> {
        let (last, before) = path.split_last()?;
        let owner = before
            .iter()
            .try_fold(class.clone(), |class, name| self.inside(eval, &class, name))?;
        self.property(eval, &owner, last)
    }

    pub fn camel(&self, eval: &Eval, class: &Arc<str>, text: &str) -> Option<Column> {
        if let Some(whole) = self.property(eval, class, text) {
            return Some(whole);
        }
        let mut length = text.len();
        for word in words(text).iter().rev() {
            length = length.saturating_sub(word.len());
            let (owner, rest) = (text.get(..length)?.trim_end_matches('_'), text.get(length..)?);
            if owner.is_empty() {
                return None;
            }
            let inner = self.inside(eval, class, owner);
            if let Some(found) = inner.and_then(|class| self.camel(eval, &class, rest.trim_start_matches('_'))) {
                return Some(found);
            }
        }
        None
    }
}
