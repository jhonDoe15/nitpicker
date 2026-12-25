//! Rules on how a class gets its collaborators. `BypassedCollaborator` (#5058): a class that is handed a clock, random source, executor, HTTP client or object
//! mapper and still builds its own or reads the ambient one. The handed-in value and the bypass are both in one
//! class, so each file answers for itself. Test sources are left out.
mod absent;
mod beans;
mod handed;
mod owned;
mod sites;
mod spring_client;
mod time;

use crate::engine::source::{SourceFile, walk};
use crate::engine::{FileRule, Project, finding::Finding};
use crate::java::helpers::under_any;
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, Resolver};

pub use beans::HandBuiltBean;
pub use owned::SelfBuiltClient;
pub use spring_client::HttpClientWithoutBootBuilder;

pub const ID: &str = "BypassedCollaborator";

const SPELLED: &[&str] = &[
    "Clock",
    "Random",
    "Executor",
    "HttpClient",
    "RestTemplate",
    "RestClient",
    "WebClient",
    "ObjectMapper",
    "JsonMapper",
];

pub struct BypassedCollaborator;

fn is_test_source(path: &str) -> bool {
    path.split(['/', '\\'])
        .collect::<Vec<_>>()
        .windows(2)
        .any(|pair| pair[0] == "src" && (pair[1] == "test" || pair[1].ends_with("Test") || pair[1] == "testFixtures"))
}

/// Whether a file is main code: under a `--main-roots` folder, or outside every test source folder without them.
pub(crate) fn in_main(project: &JavaProject, path: &str) -> bool {
    let roots = project.request.paths("--main-roots");
    if roots.is_empty() {
        !is_test_source(path)
    } else {
        under_any(path, &roots)
    }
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
        let Some(project) = project.downcast_ref::<JavaProject>() else {
            return;
        };
        if !in_main(project, &file.path) || !SPELLED.iter().any(|name| file.text.contains(name)) {
            return;
        }
        let scope = FileScope::of(file);
        let resolver = Resolver::new(&project.index, file, &scope);
        walk(file.tree.root_node(), |node| {
            if matches!(
                node.kind(),
                "class_declaration" | "record_declaration" | "enum_declaration"
            ) {
                let handed = handed::of(file, &scope, &project.index, node);
                if !handed.is_empty() {
                    sites::report(file, &resolver, node, &handed, out);
                }
            }
        });
    }
}
