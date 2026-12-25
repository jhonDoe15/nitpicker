mod held;
mod methods;
pub mod order;
mod outer;
mod takes;
#[cfg(test)]
mod tests;
pub mod twice;

use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::per_item::shape::deferred::skipped_file;
use crate::rust::rules::support::View;
use methods::Facts;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const NAMES: &[&str] = &["Mutex", "RwLock", "self."];

pub fn rules() -> [Box<dyn FileRule>; 2] {
    let files = Files::default();
    [
        Box::new(twice::LockTakenTwice(files.clone())),
        Box::new(order::OppositeLockOrder(files)),
    ]
}

#[derive(Clone, Default)]
pub struct Files(Arc<Mutex<BTreeMap<String, Arc<Facts>>>>);

impl Files {
    fn note(&self, file: &SourceFile) {
        let known = || self.0.lock().is_ok_and(|files| files.contains_key(&file.path));
        if skipped_file(file) || !NAMES.iter().any(|name| file.text.contains(name)) || known() {
            return;
        }
        let facts = Arc::new(methods::of(&View::of(file)));
        if let Ok(mut files) = self.0.lock() {
            files.insert(file.path.clone(), facts);
        }
    }

    fn noted(&self) -> BTreeMap<String, Arc<Facts>> {
        self.0.lock().map(|files| files.clone()).unwrap_or_default()
    }
}

fn finding(rule: &str, file: &str, (line, column): (usize, usize), message: String) -> Finding {
    Finding {
        file: file.to_string(),
        line,
        column,
        rule: rule.to_string(),
        message,
        symbol: None,
        priority: None,
        arguments: None,
        end: None,
    }
}
