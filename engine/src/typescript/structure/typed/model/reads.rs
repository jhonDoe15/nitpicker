//! What the models need of each file, read while the file is open for other checks of the project too.
use super::super::workspace::importers::{is_component, is_script};
use crate::pass::Opened;
use crate::typescript::runner::Project;
use crate::typescript::{calls, context};
use std::collections::HashMap;

/// The readings of one file.
pub struct FileRead {
    calls: calls::Read,
    module: context::Read,
}

/// The readings by file. A model reads a file itself that is not among them.
#[derive(Default)]
pub struct Reads {
    pub calls: HashMap<String, calls::Read>,
    pub modules: HashMap<String, context::Read>,
}

impl FromIterator<(String, FileRead)> for Reads {
    fn from_iter<Files: IntoIterator<Item = (String, FileRead)>>(files: Files) -> Reads {
        let mut reads = Reads::default();
        for (file, FileRead { calls, module }) in files {
            reads.calls.insert(file.clone(), calls);
            reads.modules.insert(file, module);
        }
        reads
    }
}

/// Whether the file is code, or markup that may hold code.
pub fn holds_code(file: &str) -> bool {
    is_script(file) || is_component(file)
}

pub fn is_test(project: &Project, file: &str) -> bool {
    project.layout.is_test_path(file) || project.layout.is_test_file(file)
}

pub fn read(project: &Project, file: &str, opened: &Opened) -> FileRead {
    let module = context::read(file, opened);
    let exports = module.as_ref().ok().map(|module| module.exports.as_slice());
    FileRead {
        calls: calls::read(file, is_test(project, file), opened, exports),
        module,
    }
}
