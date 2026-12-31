use crate::typescript::hidden_failure::consumers::origin;
use crate::typescript::outlived_timeout::world::at::At;
use crate::typescript::outlived_timeout::world::index::Index;
use crate::typescript::outlived_timeout::world::{Shelf, World, written};
use oxc_allocator::Allocator;
use oxc_ast::AstKind;
use rayon::prelude::*;
use std::collections::HashSet;
use std::path::PathBuf;

const REPEATING: &[&str] = &["repeat", "upsertJobScheduler", ".every(", ".schedule("];
const READING: &[&str] = &["waitUntilFinished", "returnvalue", "getChildrenValues", ".finished("];

#[derive(Default)]
pub struct Facts {
    repeated: HashSet<String>,
    reading: Vec<String>,
}

impl Facts {
    pub fn of(files: &[PathBuf], index: &Index) -> Facts {
        let texts: Vec<(&PathBuf, String)> = files
            .par_iter()
            .filter_map(|file| written(file).map(|text| (file, text)))
            .collect();
        let has = |text: &str, signs: &[&str]| signs.iter().any(|sign| text.contains(sign));
        let repeated = texts
            .par_iter()
            .filter(|(_, text)| has(text, REPEATING))
            .flat_map_iter(|(file, _)| {
                let allocator = Allocator::default();
                let shelf = Shelf::new(&allocator);
                let world = World::new(&shelf, index);
                let Some(read) = world.file(file) else {
                    return Vec::new();
                };
                world
                    .whole(read)
                    .all()
                    .filter_map(|at| scheduled(&world, at))
                    .collect::<Vec<_>>()
            })
            .collect();
        let reading = texts
            .into_iter()
            .filter(|(_, text)| has(text, READING))
            .map(|(_, text)| text)
            .collect();
        Facts { repeated, reading }
    }

    pub fn repeats(&self, queue: &str) -> bool {
        self.repeated.contains(queue)
    }

    pub fn reads(&self, queue: &str) -> bool {
        let quoted = [format!("'{queue}'"), format!("\"{queue}\""), format!("`{queue}`")];
        self.reading
            .iter()
            .any(|text| quoted.iter().any(|name| text.contains(name.as_str())))
    }
}

fn scheduled<'w>(world: &World<'w>, at: At<'w>) -> Option<String> {
    if !matches!(at.kind(), AstKind::CallExpression(_)) {
        return None;
    }
    let (object, method) = at.callee()?.member()?;
    let named = |index: usize| at.argument(index).and_then(|name| world.string(name));
    let repeats = || {
        at.arguments().into_iter().skip(1).any(|given| {
            world
                .object(given)
                .is_some_and(|options| world.property(options, "repeat").is_some())
        })
    };
    match method {
        "add" if repeats() => origin::queue_name(world, object),
        "upsertJobScheduler" => origin::queue_name(world, object),
        "every" if origin::is_from(world, object, &["agenda", "@hokify/agenda"]) => named(1),
        "schedule" if origin::is_from(world, object, &["pg-boss"]) => named(0),
        _ => None,
    }
}
