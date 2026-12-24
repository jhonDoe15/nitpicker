//! `GitWithInheritedEnvironmentInTest` (#5416): test code that runs a writing git command in another folder with the
//! parent environment. Under a git hook `GIT_DIR` wins over the folder, so the write lands in the hook's repository.
//! A file that names git's variables, or clears the environment, is taken to handle them.
mod command;
#[cfg(test)]
mod tests;

use super::helpers::report;
use super::serial_fixtures::{in_test_source_set, is_test_source};
use crate::engine::source::SourceFile;
use crate::engine::{FileRule, finding::Finding};
use crate::git_commands::{classify, handles_git_variables, of_line};

pub const ID: &str = "GitWithInheritedEnvironmentInTest";

const MESSAGE: &str = "This test runs git in another folder with the parent environment, so under a git hook GIT_DIR \
                       makes it write to the hook's repository. Remove every GIT_ variable from the process's \
                       environment().";

pub struct GitWithInheritedEnvironmentInTest;

/// `environment().clear()`, in one piece or through a variable that holds the map.
fn clears_environment(source: &str) -> bool {
    source.match_indices(".environment()").any(|(at, call)| {
        let held = source[..at].rsplit_once('=').and_then(|(before, _)| before.split_whitespace().next_back());
        source[at + call.len()..].starts_with(".clear()") || held.is_some_and(|name| source.contains(&format!("{name}.clear()")))
    })
}

impl FileRule for GitWithInheritedEnvironmentInTest {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let text = &file.text;
        if !(is_test_source(&file.path) || in_test_source_set(&file.path)) || !text.contains("git") {
            return;
        }
        if handles_git_variables(text) || clears_environment(text) {
            return;
        }
        let temporary = ["TempDir", "createTempDirectory", "TemporaryFolder", "createTempDir"]
            .iter()
            .any(|word| text.contains(word));
        let mut reported = None;
        for run in command::commands(file) {
            let command = match &run.line {
                Some(line) => of_line(line),
                None => Some(classify(&run.words)),
            };
            let Some(command) = command else { continue };
            if command.writes_in(temporary) && (run.moved || command.moved) && reported.replace(run.node.id()) != Some(run.node.id()) {
                report(out, file, run.node, ID, MESSAGE.to_string());
            }
        }
    }
}
