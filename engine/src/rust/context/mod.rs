mod declarations;
mod items;
mod join;
mod shapes;
#[cfg(test)]
mod tests;

use crate::context::command::Model;
use crate::engine::report::{self, Reason};
use crate::engine::source::SourceFile;
use crate::engine::{self, Language};
use crate::rust::Rust;
use crate::rust::test_modules::TestModules;
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub use declarations::visibility;
pub use items::Collected;

const PASS: &str = "context";

/// A file of the run. It is parsed when something first asks for it and kept for all that ask later.
pub struct Listed {
    pub path: PathBuf,
    pub shown: String,
    parsed: OnceLock<Option<SourceFile>>,
}

impl Listed {
    pub fn new(path: PathBuf, shown: String) -> Listed {
        Listed {
            path,
            shown,
            parsed: OnceLock::new(),
        }
    }

    /// `None` when the file cannot be read.
    pub fn file(&self) -> Option<&SourceFile> {
        self.parsed
            .get_or_init(|| engine::runner::parse(&self.path, &Rust))
            .as_ref()
    }
}

type Read = Result<Vec<Collected>, (serde_json::Value, String)>;

fn package_of(listed: &Listed) -> String {
    crate::rust::crates::module_name(&listed.path).unwrap_or_else(|| {
        let shown = listed.shown.strip_suffix(".rs").unwrap_or(&listed.shown);
        shown.strip_suffix("/mod").unwrap_or(shown).replace('/', "::")
    })
}

fn collect(file: &SourceFile, listed: &Listed, package: &str, tests: &TestModules) -> Vec<Collected> {
    let test = tests.holds(Path::new(&file.path));
    if test {
        Vec::new()
    } else {
        items::of(file, &listed.shown, package)
    }
}

fn read(listed: &Listed, tests: &TestModules) -> Read {
    let package = package_of(listed);
    let lost = |detail: &str| {
        let hand_back = report::fact_hand_back(&listed.shown, Reason::Unparsed, Some(detail));
        Err((hand_back, package.clone()))
    };
    let Some(file) = listed.file() else {
        return lost("cannot read");
    };
    if !engine::guard::within_limit(&file.tree) {
        return lost(engine::guard::TOO_DEEP);
    }
    if Rust.broken(file) {
        return lost("syntax error");
    }
    match engine::guard::file(PASS, &listed.shown, || collect(file, listed, &package, tests)) {
        Ok(collected) => Ok(collected),
        Err(reason) => lost(&reason),
    }
}

pub fn model(files: &[Listed], tests: &TestModules) -> Model {
    let read: Vec<Read> = files.par_iter().map(|listed| read(listed, tests)).collect();
    let mut collected = Vec::new();
    let mut model = Model {
        units: Vec::new(),
        hand_backs: Vec::new(),
        incomplete: Default::default(),
    };
    for result in read {
        match result {
            Ok(found) => collected.extend(found),
            Err((hand_back, package)) => {
                model.hand_backs.push(hand_back);
                model.incomplete.insert(package);
            }
        }
    }
    model.units = join::units(collected);
    model
}
