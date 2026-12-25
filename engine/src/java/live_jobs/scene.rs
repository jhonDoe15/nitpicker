//! What the sources of the whole project say about timers, read once.
use super::settings::files::module;
use super::switches::{CONDITIONAL, SCHEDULING};
use crate::java::types::index::simple_name;
use crate::java::types::project::JavaProject;
use crate::java::wiring::in_main;
use regex::Regex;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::LazyLock;

/// Text of a test source that may replace or stop what runs the timers.
const REPLACES_TIMERS: [&str; 9] = [
    "ScheduledAnnotationBeanPostProcessor",
    "TaskScheduler",
    "taskScheduler",
    "SchedulingConfigurer",
    "ScheduledTaskHolder",
    "ScheduledTaskRegistrar",
    "ScheduledExecutorService",
    "internalScheduledAnnotationProcessor",
    "TaskManagementConfigUtils",
];
/// Text of a main source with which a test may stop the timers.
const STOPS_TIMERS: [&str; 2] = ["ScheduledTaskHolder", "ScheduledAnnotationBeanPostProcessor"];
const APPLICATIONS: [&str; 2] = ["SpringBootApplication", "SpringBootConfiguration"];
/// Text of an application class that chooses which classes it loads.
const CHOOSES_CLASSES: [&str; 3] = ["ComponentScan", "scanBasePackages", "excludeFilters"];

/// What a main source that sets up the timers itself writes.
const SCHEDULERS: [&str; 2] = ["TaskScheduler", "ScheduledExecutorService"];

static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\w+").expect("pattern"));
static IMPLEMENTS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bclass\s+(\w+)[^{;]*?\bimplements\s+([^{;]+)\{").expect("pattern"));
static PACKAGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\s*package\s+([\w.]+)\s*;").expect("pattern"));

pub fn package_of(text: &str) -> &str {
    PACKAGE
        .captures(text)
        .and_then(|found| found.get(1))
        .map_or("", |name| name.as_str())
}

/// Whether a package is `outer` or below it.
pub fn is_within(package: &str, outer: &str) -> bool {
    package
        .strip_prefix(outer)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

pub struct Application {
    pub path: String,
    pub package: String,
    pub chooses_classes: bool,
}

#[derive(Default)]
pub struct Scene {
    /// The main sources that write `@EnableScheduling`.
    pub enabling: Vec<String>,
    /// The main classes whose file writes `@Scheduled`.
    pub jobs: HashSet<String>,
    /// The test sources by the simple name of each class they declare.
    pub tests: HashMap<String, Vec<String>>,
    /// The main classes that implement each interface, by its simple name.
    pub implementations: HashMap<String, Vec<String>>,
    /// The folders that hold the main sources of each module.
    pub modules: BTreeSet<PathBuf>,
    applications: Vec<Application>,
    /// The packages in which a test source declares an application of its own.
    test_applications: Vec<String>,
}

impl Scene {
    pub fn of(project: &JavaProject) -> Scene {
        let mut scene = Scene::default();
        let mut classes: HashMap<&String, Vec<&String>> = HashMap::new();
        for (class, path) in &project.sources {
            classes.entry(path).or_default().push(class);
        }
        let mut replaced = false;
        for (path, classes) in classes {
            let Ok(text) = std::fs::read_to_string(path) else {
                continue;
            };
            if in_main(project, path) {
                replaced |= CONDITIONAL.is_match(&text) && SCHEDULERS.iter().any(|mark| text.contains(mark));
                replaced |= STOPS_TIMERS.iter().any(|mark| text.contains(mark));
                scene.modules.extend(module(path));
                scene.read_main(path, &text, &classes);
            } else if !scene.read_test(path, &text, &classes) {
                replaced = true;
            }
        }
        if replaced {
            return Scene::default();
        }
        scene.enabling.sort();
        scene.implementations.values_mut().for_each(|classes| classes.sort());
        scene.applications.sort_by(|one, other| one.path.cmp(&other.path));
        scene
    }

    fn read_main(&mut self, path: &str, text: &str, classes: &[&String]) {
        if text.contains(SCHEDULING) {
            self.enabling.push(path.to_string());
        }
        for found in IMPLEMENTS.captures_iter(text) {
            let own = classes.iter().filter(|class| simple_name(class) == &found[1]);
            for (class, name) in own.flat_map(|class| WORD.find_iter(&found[2]).map(move |name| (class, name))) {
                self.implementations
                    .entry(name.as_str().to_string())
                    .or_default()
                    .push(class.to_string());
            }
        }
        if text.contains("@Scheduled") {
            self.jobs.extend(classes.iter().map(|class| class.to_string()));
        }
        if APPLICATIONS.iter().any(|mark| text.contains(mark)) {
            self.applications.push(Application {
                path: path.to_string(),
                package: package_of(text).to_string(),
                chooses_classes: CHOOSES_CLASSES.iter().any(|mark| text.contains(mark)),
            });
        }
    }

    /// Whether the timers run as the main sources say.
    fn read_test(&mut self, path: &str, text: &str, classes: &[&String]) -> bool {
        if APPLICATIONS.iter().any(|mark| text.contains(mark)) {
            self.test_applications.push(package_of(text).to_string());
        }
        for class in classes {
            self.tests
                .entry(simple_name(class).to_string())
                .or_default()
                .push(path.to_string());
        }
        !REPLACES_TIMERS.iter().any(|mark| text.contains(mark))
    }

    /// The one application of its module that Spring Boot starts for a test of this package.
    pub fn application(&self, test: &str, package: &str) -> Option<&Application> {
        let is_near = |application: &&Application| {
            is_within(package, &application.package) && module(&application.path) == module(test)
        };
        let mut near = self.applications.iter().filter(is_near);
        let found = near.next().filter(|_| near.next().is_none())?;
        let replaced = self.test_applications.iter().any(|other| is_within(package, other));
        (!replaced).then_some(found)
    }
}
