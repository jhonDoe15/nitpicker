//! `BypassedCollaborator` (#5058): a class that is handed a clock, random source, executor, HTTP client or object
//! mapper and still builds its own or reads the ambient one. The handed-in value and the bypass are both in one
//! class, so each file answers for itself. Test sources are left out.
mod absent;
mod handed;
mod sites;
mod time;

use crate::engine::source::{SourceFile, walk};
use crate::engine::{FileRule, Project, finding::Finding};
use crate::java::helpers::under_any;
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, Resolver};

pub const ID: &str = "BypassedCollaborator";

const SPELLED: &[&str] = &["Clock", "Random", "Executor", "HttpClient", "RestTemplate", "RestClient", "WebClient", "ObjectMapper", "JsonMapper"];

pub struct BypassedCollaborator;

fn is_test_source(path: &str) -> bool {
    path.split(['/', '\\']).collect::<Vec<_>>().windows(2).any(|pair| pair[0] == "src" && (pair[1] == "test" || pair[1].ends_with("Test") || pair[1] == "testFixtures"))
}

impl FileRule for BypassedCollaborator {
    fn id(&self) -> &'static str {
        ID
    }
    fn needs_project(&self) -> bool {
        true
    }
    fn check(&self, _file: &SourceFile, _out: &mut Vec<Finding>) {}
    fn check_in(&self, file: &SourceFile, project: &Project, out: &mut Vec<Finding>) {
        let Some(project) = project.downcast_ref::<JavaProject>() else { return };
        let roots = project.request.paths("--main-roots");
        let main = if roots.is_empty() { !is_test_source(&file.path) } else { under_any(&file.path, &roots) };
        if !main || !SPELLED.iter().any(|name| file.text.contains(name)) {
            return;
        }
        let scope = FileScope::of(file);
        let resolver = Resolver::new(&project.index, file, &scope);
        walk(file.tree.root_node(), |node| {
            if matches!(node.kind(), "class_declaration" | "record_declaration" | "enum_declaration") {
                let handed = handed::of(file, &scope, &project.index, node);
                if !handed.is_empty() {
                    sites::report(file, &resolver, node, &handed, out);
                }
            }
        });
    }
}
