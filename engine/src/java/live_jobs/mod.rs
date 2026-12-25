//! `LiveScheduledJobInTest` (#4970): a Spring context test runs a `@Scheduled` job by hand while the timer of the same
//! context runs it too. The timer can take the rows the test just stored, or hold them while the test's own run passes
//! them over, so the test fails by timing.
mod context;
mod scene;
pub(crate) mod settings;
mod stores;
mod switches;
mod timers;

use super::fields::Fields;
use super::helpers::{declarators, enclosing_method, modifiers, report};
use super::types::index::simple_name;
use super::types::model::Type;
use super::types::project::JavaProject;
use super::types::scope::{FileScope, Resolver};
use super::wiring::in_main;
use crate::engine::runner::parse;
use crate::engine::source::{SourceFile, Up, walk};
use crate::engine::{FileRule, Project, finding::Finding};
use crate::java::Java;
use context::ContextTest;
use context::evidence::{Expected, hides_field, is_settled, runs_plainly};
use scene::{Application, Scene, is_within, package_of};
use settings::Settings;
use settings::files::{Files, module, source_set};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use stores::Reach;
use tree_sitter::Node;

pub const ID: &str = "LiveScheduledJobInTest";

const BEANS: [&str; 5] = ["Component", "Service", "Repository", "Controller", "RestController"];

#[derive(Default)]
pub struct LiveScheduledJobInTest {
    scene: OnceLock<Scene>,
    files: Mutex<HashMap<Vec<PathBuf>, Arc<Files>>>,
}

/// The class that surely switches scheduling on in the application of the test, if the test does not name it.
fn scheduling_is_on(
    project: &JavaProject,
    path: &str,
    (test, application): (&ContextTest, &Application),
    settings: &Settings,
) -> bool {
    let Some(file) = parse(&path.into(), &Java) else {
        return false;
    };
    let scanned = !application.chooses_classes && is_within(package_of(&file.text), &application.package);
    let mut on = false;
    walk(file.tree.root_node(), |node| {
        if node.kind() != "class_declaration" {
            return;
        }
        let marks = switches::annotations(&file, node);
        let has = |mark: &str| marks.iter().any(|(name, _)| name == mark);
        let found = path == application.path && has("SpringBootApplication")
            || scanned && (has("Configuration") || BEANS.iter().any(|bean| has(bean)));
        let named = node
            .field("name")
            .is_some_and(|name| test.text.contains(file.text_of(name)));
        let named = named && path != application.path;
        on |= has("EnableScheduling") && found && !named && switches::always_loaded(project, &file, node, settings);
    });
    on
}

/// The seconds between two runs of the job `class.method`, when its timer surely fires in the test.
fn live_job(project: &JavaProject, class: &str, method: &str, settings: &Settings) -> Option<f64> {
    let file = parse(&project.sources.get(class)?.into(), &Java)?;
    let declared = stores::declaration(&file, class)?;
    let bean = switches::annotations(&file, declared)
        .iter()
        .any(|(name, _)| BEANS.contains(&name.as_str()));
    if !bean || !switches::always_loaded(project, &file, declared, settings) {
        return None;
    }
    let mut every = None;
    walk(declared, |node| {
        let named = node.kind() == "method_declaration"
            && node.field("name").is_some_and(|name| file.text_of(name) == method)
            && node
                .field("parameters")
                .is_some_and(|list| list.named_child_count() == 0);
        let Some(body) = node.field("body").filter(|_| named) else {
            return;
        };
        if !switches::may_skip(&file, declared, body, settings) {
            let marks = switches::annotations(&file, node);
            let timers = marks.iter().filter(|(name, _)| name == "Scheduled");
            every = timers
                .filter_map(|(_, mark)| timers::fires_every(project, settings, file.text_of(*mark)))
                .next();
        }
    });
    every
}

/// The fields Spring fills, by name, with the class of each.
fn injected(resolver: &Resolver, class: Node) -> HashMap<String, String> {
    let mut found = HashMap::new();
    walk(class, |node| {
        if node.kind() != "field_declaration"
            || !switches::annotations(resolver.file, node)
                .iter()
                .any(|(name, _)| name == "Autowired")
        {
            return;
        }
        for declarator in declarators(node) {
            if let Some(name) = declarator.field("name")
                && let Some(Type::Class(class, _)) = resolver.declared_type(node, Some(declarator))
            {
                found.insert(resolver.file.text_of(name).to_string(), class);
            }
        }
    });
    found
}

fn shown(seconds: f64) -> String {
    if seconds < 1.0 {
        format!("{} ms", (seconds * 1000.0).round())
    } else {
        format!("{} s", seconds.round())
    }
}

/// A call by hand of a job's method, on a field that Spring fills.
struct Run<'t> {
    call: Node<'t>,
    job: String,
    method: String,
}

fn nearest_class(call: Node) -> Option<Node> {
    std::iter::successors(call.up(), |inner| inner.up()).find(|outer| outer.kind() == "class_declaration")
}

/// The calls of scheduled classes in the test's own methods that a timer may disturb.
fn runs<'t>(project: &JavaProject, scene: &Scene, file: &SourceFile, class: Node<'t>) -> Vec<Run<'t>> {
    let scope = FileScope::of(file);
    let fields = injected(&Resolver::new(&project.index, file, &scope), class);
    let mut found = Vec::new();
    walk(class, |call| {
        let bare = call
            .field("arguments")
            .is_some_and(|list| list.named_child_count() == 0);
        if call.kind() != "method_invocation" || !bare {
            return;
        }
        let Some(object) = call.field("object").map(|object| file.text_of(object)) else {
            return;
        };
        let field = object.trim_start_matches("this.");
        let Some(job) = fields.get(field).filter(|job| scene.jobs.contains(*job)) else {
            return;
        };
        let Some(method) = call.field("name").map(|name| file.text_of(name).to_string()) else {
            return;
        };
        let own = nearest_class(call).is_some_and(|nearest| nearest.id() == class.id());
        let plain = enclosing_method(call).is_some_and(|around| {
            !is_settled(project, file, around) && !(field == object && hides_field(file, around, field))
        });
        if own && plain && runs_plainly(file, call) {
            found.push(Run {
                call,
                job: job.clone(),
                method,
            });
        }
    });
    found
}

impl LiveScheduledJobInTest {
    fn check_class(&self, file: &SourceFile, project: &JavaProject, class: Node, out: &mut Vec<Finding>) {
        let scene = self.scene.get_or_init(|| Scene::of(project));
        if scene.enabling.is_empty() {
            return;
        }
        let runs = runs(project, scene, file, class);
        if runs.is_empty() {
            return;
        }
        let Some(application) = scene.application(&file.path, package_of(&file.text)) else {
            return;
        };
        let test = ContextTest::of(project, file, class).and_then(|test| test.with_named_sources(scene));
        let Some(test) = test else { return };
        let mut timers: HashMap<(String, String), Option<(f64, Reach)>> = HashMap::new();
        let mut reported = HashSet::new();
        for run in runs {
            let key = (run.job.clone(), run.method.clone());
            let Some(expected) = Expected::of(file, run.call).filter(|expected| !expected.is_empty()) else {
                continue;
            };
            let timer = timers.entry(key.clone()).or_insert_with(|| {
                let every = self.live(project, scene, (&test, application), &run)?;
                Some((every, Reach::of(project, scene, (&run.job, &run.method), test.mocked())))
            });
            if let Some((every, reach)) = timer
                && expected.breaks_with(reach)
                && reported.insert(key)
            {
                report(out, file, run.call, ID, message(&run, *every));
            }
        }
    }

    /// The seconds between two runs of the job's timer, when it surely runs in the context of the test.
    fn live(
        &self,
        project: &JavaProject,
        scene: &Scene,
        (test, application): (&ContextTest, &Application),
        run: &Run,
    ) -> Option<f64> {
        let path = project.sources.get(&run.job).filter(|path| in_main(project, path))?;
        let own = test.paths.first()?;
        let (job_module, test_module) = (module(path)?, module(own)?);
        let near = scene
            .enabling
            .iter()
            .filter(|enabling| module(enabling).is_some_and(|module| module == job_module || module == test_module));
        let settings = Settings::new(self.files_of(scene, &job_module, own)?, &test.text);
        let every = live_job(project, &run.job, &run.method, &settings)?;
        let on = near
            .into_iter()
            .any(|path| scheduling_is_on(project, path, (test, application), &settings));
        on.then_some(every)
    }

    /// The settings files of the job's module and the test's, read once for each pair.
    fn files_of(&self, scene: &Scene, job_module: &PathBuf, test: &str) -> Option<Arc<Files>> {
        let mut modules = vec![module(test)?, job_module.clone()];
        modules.dedup();
        let set = source_set(test)?;
        let key: Vec<PathBuf> = modules.iter().cloned().chain([PathBuf::from(set)]).collect();
        let mut files = self.files.lock().unwrap_or_else(PoisonError::into_inner);
        Some(
            files
                .entry(key)
                .or_insert_with(|| {
                    let every: Vec<PathBuf> = scene.modules.iter().cloned().collect();
                    Arc::new(Files::of(&modules, set, &every))
                })
                .clone(),
        )
    }
}

/// Whether the class only holds tests that its subclasses run, each with settings of its own.
fn is_abstract(file: &SourceFile, class: Node) -> bool {
    modifiers(class).is_some_and(|written| file.text_of(written).split_whitespace().any(|word| word == "abstract"))
}

fn message(run: &Run, every: f64) -> String {
    format!(
        "The timer of this context runs {}.{} every {} as well: @Scheduled is live in the test. It can take or change \
         the rows before this call does, or hold them so that this call finds none, and then the test fails by timing. \
         Keep the timers off in tests: put @EnableScheduling behind a property that the test settings set to false.",
        simple_name(&run.job),
        run.method,
        shown(every)
    )
}

impl FileRule for LiveScheduledJobInTest {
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
        if !file.text.contains("Autowired") || in_main(project, &file.path) {
            return;
        }
        walk(file.tree.root_node(), |node| {
            if node.kind() == "class_declaration" && !is_abstract(file, node) {
                self.check_class(file, project, node, out);
            }
        });
    }
}
