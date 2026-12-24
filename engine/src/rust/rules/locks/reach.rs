use super::facts::{Call, Facts, Method};
use super::takes::{Library, Take};
use crate::rust::bindings::head;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

#[derive(Default)]
pub struct Methods<'f> {
    by_id: HashMap<&'f str, Option<&'f Method>>,
    fields: HashMap<(&'f str, &'f str), Option<&'f str>>,
}

impl<'f> Methods<'f> {
    pub fn by_package(files: &'f BTreeMap<String, Facts>) -> HashMap<&'f Path, Methods<'f>> {
        let mut packages: HashMap<&Path, Methods> = HashMap::new();
        for facts in files.values() {
            let Methods { by_id, fields } = packages.entry(&facts.package).or_default();
            for method in &facts.methods {
                by_id.entry(method.id.as_str()).and_modify(|kept| *kept = None).or_insert(Some(method));
            }
            for field in &facts.fields {
                let key = (field.owner.as_str(), field.name.as_str());
                fields.entry(key).and_modify(|kept| *kept = None).or_insert(Some(field.written.as_str()));
            }
        }
        packages
    }

    pub fn library(&self, holder: &str, take: &Take) -> Option<Library> {
        let mut at = holder;
        for name in &take.path {
            at = head(self.fields.get(&(at, name.as_str())).copied().flatten()?);
        }
        let (library, shared) = Library::of(at)?;
        take.fits(shared).then_some(library)
    }

    pub fn locks_again(&self, call: &'f Call, held: &Take, library: Library) -> Option<&'f str> {
        let mut seen = HashSet::new();
        let mut waiting = vec![call];
        while let Some(call) = waiting.pop() {
            let Some(method) = self.by_id.get(call.target.as_str()).copied().flatten() else { continue };
            if (method.asynchronous && !call.awaited) || !seen.insert(method.id.as_str()) {
                continue;
            }
            if method.takes.iter().any(|take| take.clashes(held, library)) {
                return Some(&call.name);
            }
            waiting.extend(&method.calls);
        }
        None
    }
}
