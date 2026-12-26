use super::candidates::Candidate;
use super::compiled::{CompiledCalls, classes_by_source, compiled_calls};
use super::place::Places;
use super::signature::Signature;
use super::written::WrittenCalls;
use crate::java::index::query::View;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

struct Calls {
    written: WrittenCalls,
    compiled: Option<CompiledCalls>,
}

pub struct Sources<'a> {
    names: HashSet<&'a str>,
    classes: HashMap<PathBuf, Vec<PathBuf>>,
    places: HashMap<PathBuf, Option<Places>>,
    calls: HashMap<PathBuf, Option<Calls>>,
}

impl<'a> Sources<'a> {
    pub fn of(view: &View, names: HashSet<&'a str>) -> Sources<'a> {
        let classes = if names.is_empty() {
            HashMap::new()
        } else {
            classes_by_source(view)
        };
        Sources {
            names,
            classes,
            places: HashMap::new(),
            calls: HashMap::new(),
        }
    }

    pub fn unused_at(&mut self, view: &View, method: &Candidate, is_tested: bool) -> Option<usize> {
        let source = method.owner.source.as_deref()?;
        let owner = view.index.names.text(method.owner.name);
        let places = self
            .places
            .entry(source.to_path_buf())
            .or_insert_with(|| Places::read(source));
        let line = places.as_ref()?.line(owner, &method.signature, is_tested)?;
        let implementers = method.implementers.iter().map(|name| view.index.names.text(*name));
        let naming: BTreeSet<&str> = std::iter::once(owner)
            .chain(implementers)
            .flat_map(|name| view.files_naming(name.rsplit(['/', '$']).next().unwrap_or(name)))
            .collect();
        let naming = naming.into_iter().map(PathBuf::from).filter(|file| file != source);
        let files: Vec<PathBuf> = std::iter::once(source.to_path_buf()).chain(naming).collect();
        (!files.iter().any(|file| self.may_call(file, &method.signature))).then_some(line)
    }

    fn may_call(&mut self, file: &Path, signature: &Signature) -> bool {
        let Some(classes) = self
            .classes
            .get(file)
            .filter(|_| file.extension().is_some_and(|kind| kind == "java"))
        else {
            return false;
        };
        let names = &self.names;
        let calls = self
            .calls
            .entry(file.to_path_buf())
            .or_insert_with(|| read(file, names));
        let Some(Calls { written, compiled }) = calls else {
            return true;
        };
        if !written.names(signature.name) {
            return false;
        }
        let compiled = compiled.get_or_insert_with(|| compiled_calls(classes).unwrap_or_default());
        written.may_call(signature, compiled)
    }
}

fn read(file: &Path, names: &HashSet<&str>) -> Option<Calls> {
    let source = crate::engine::runner::parse(&file.to_path_buf(), &crate::java::Java)?;
    Some(Calls {
        written: WrittenCalls::read(&source, |name| names.contains(name)),
        compiled: None,
    })
}
