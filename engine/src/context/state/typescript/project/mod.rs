mod classes;
mod file;
mod handed;
mod receiver;
mod summary;

use crate::context::state::facts::{Declared, Open};
use crate::engine::report::{self, Reason};
use crate::typescript::rules::support::view::View;
use classes::Classes;
use file::{Loose, Read, Touched};
use rayon::prelude::*;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use summary::Summary;

pub struct Request<'a> {
    pub project: &'a Path,
    pub files: Vec<String>,
    pub published: Vec<String>,
    pub other: Vec<String>,
}

fn parsed<R>(request: &Request, relative: &str, run: impl FnOnce(&crate::typescript::ParsedFile) -> R) -> Option<R> {
    if !crate::context::command::inside(relative) {
        return None;
    }
    let path = request.project.join(relative);
    let text = std::fs::read_to_string(&path).ok()?;
    let read = crate::engine::guard::file(super::super::PASS, relative, || {
        crate::typescript::with_parsed(&path.to_string_lossy(), &text, |file| {
            (!(file.panicked || !file.errors.is_empty())).then(|| run(file))
        })
    });
    read.ok().flatten()
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|letter: char| !(letter.is_alphanumeric() || letter == '_' || letter == '$'))
}

fn unread(request: &Request, broken: &[String]) -> HashSet<String> {
    let mut found = HashSet::new();
    for relative in request.other.iter().chain(broken) {
        let path = request.project.join(relative).to_string_lossy().into_owned();
        let text = String::from_utf8_lossy(&crate::cli::args::read_bytes(&path)).into_owned();
        found.extend(words(&text).map(str::to_string));
    }
    found
}

#[derive(Default)]
struct Joined {
    touched: HashMap<usize, Vec<Touched>>,
    loose: HashMap<(usize, String), Loose>,
    reflected: HashSet<usize>,
    bound: HashSet<usize>,
}

impl Joined {
    fn take(&mut self, read: &mut Read) {
        for (owner, touched) in read.touched.drain(..) {
            self.touched.entry(owner).or_default().push(touched);
        }
        for (key, loose) in read.loose.drain() {
            let known = self.loose.entry(key).or_default();
            known.written |= loose.written;
            known.shared |= loose.shared;
        }
        self.reflected.extend(read.reflected.drain());
        self.bound.extend(read.bound.drain());
    }
}

fn redeclared(classes: &Classes) -> HashSet<(usize, String)> {
    let mut found = HashSet::new();
    for (id, class) in classes.list.iter().enumerate() {
        for base in classes.ancestors(id) {
            found.extend(
                class
                    .fields
                    .intersection(&classes.list[base].fields)
                    .map(|name| (base, name.clone())),
            );
        }
    }
    found
}

impl Joined {
    fn inherited(&mut self, classes: &Classes) {
        let bases = |ids: &HashSet<usize>| ids.iter().flat_map(|id| classes.ancestors(*id)).collect::<Vec<_>>();
        self.bound.extend(bases(&self.bound));
        let below = (0..classes.list.len()).filter(|id| !classes.ancestors(*id).is_disjoint(&self.reflected));
        let below: Vec<usize> = below.collect();
        self.reflected.extend(bases(&self.reflected));
        self.reflected.extend(below);
    }
}

struct Outside<'a> {
    joined: Joined,
    unread: HashSet<String>,
    redeclared: HashSet<(usize, String)>,
    published: HashSet<&'a str>,
}

fn finish(own: file::Own, relative: &str, classes: &Classes, outside: &mut Outside) -> Declared {
    let file::Own {
        class,
        mut declared,
        mut written,
        mut shared,
    } = own;
    let Some(id) = class else { return declared };
    let mut opened = HashSet::new();
    for touched in outside.joined.touched.remove(&id).unwrap_or_default() {
        declared.bodies.extend(touched.bodies);
        written.extend(touched.written);
        shared.extend(touched.shared);
        opened.extend(touched.opened);
    }
    let public = &classes.list[id].fields;
    for field in declared.fields.iter_mut().filter(|field| public.contains(&field.name)) {
        let loose = outside.joined.loose.get(&(id, field.name.clone()));
        let reason = if loose.is_some_and(|loose| loose.written) {
            Some(Open::UnknownReceiver)
        } else if opened.contains(&field.name) || outside.redeclared.contains(&(id, field.name.clone())) {
            Some(Open::Unrecognised)
        } else if outside.published.contains(relative) || outside.unread.contains(&field.name) {
            Some(Open::Visible)
        } else if outside.joined.bound.contains(&id) {
            Some(Open::Serialized)
        } else {
            outside.joined.reflected.contains(&id).then_some(Open::Reflective)
        };
        field.open = match field.open {
            Some(Open::NeverWritten) => reason.or((!written.contains(&field.name)).then_some(Open::NeverWritten)),
            found => found.or(reason),
        };
        field.shared |= shared.contains(&field.name) || loose.is_some_and(|loose| loose.shared);
    }
    declared
}

pub fn read(request: &Request) -> (Vec<(String, Vec<Declared>)>, Vec<Value>) {
    let summaries: Vec<Result<(String, Summary), String>> = request
        .files
        .par_iter()
        .enumerate()
        .map(|(at, relative)| {
            let found = parsed(request, relative, |file| {
                summary::of(at, View::of(file.program, file.halves).program())
            });
            found
                .map(|summary| (relative.clone(), summary))
                .ok_or_else(|| relative.clone())
        })
        .collect();
    let (mut files, mut kept, mut broken) = (Vec::new(), Vec::new(), Vec::new());
    for result in summaries {
        match result {
            Ok((file, mut summary)) => {
                summary.classes.iter_mut().for_each(|class| class.file = files.len());
                files.push(file);
                kept.push(summary);
            }
            Err(file) => broken.push(file),
        }
    }
    let classes = Classes::new(files.clone(), kept);
    let results: Vec<Option<Read>> = files
        .par_iter()
        .enumerate()
        .map(|(at, relative)| parsed(request, relative, |file| file::of(file, at, &files, &classes)))
        .collect();
    let failed = files.iter().zip(&results).filter(|(_, read)| read.is_none());
    broken.extend(failed.map(|(file, _)| file.clone()));
    let mut reads: Vec<Read> = results.into_iter().map(Option::unwrap_or_default).collect();
    let mut joined = Joined::default();
    for read in &mut reads {
        joined.take(read);
    }
    joined.inherited(&classes);
    let published = request.published.iter().map(String::as_str).collect();
    let unread = unread(request, &broken);
    let mut outside = Outside {
        joined,
        unread,
        redeclared: redeclared(&classes),
        published,
    };
    let states = files
        .iter()
        .zip(reads)
        .map(|(relative, read)| {
            let owners = read
                .owners
                .into_iter()
                .map(|own| finish(own, relative, &classes, &mut outside))
                .collect();
            (relative.clone(), owners)
        })
        .collect();
    let lost = |file: &String| report::fact_hand_back(file, Reason::Unparsed, None);
    (states, broken.iter().map(lost).collect())
}
