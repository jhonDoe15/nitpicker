//! `ValidationProviderMissing` (#5012): Spring looks for a Bean Validation provider at start-up and goes on without one
//! when there is none, so in a Spring Boot application with only the annotations on its class path, `@Valid` and
//! `@Validated` check nothing. The class path comes from the build (`--main-classpath`); without it nothing is reported.
use super::shape::{CASCADE, marked};
use super::{PROPERTIES, VALIDATED, constraint, simple};
use crate::engine::finding::Finding;
use crate::engine::source::{SourceFile, parent, walk};
use crate::engine::{FileRule, Project};
use crate::java::helpers::{annotation_names, report};
use crate::java::types::project::JavaProject;
use crate::java::types::scope::FileScope;
use crate::java::wiring::in_main;
use std::path::Path;
use std::sync::Mutex;
use tree_sitter::Node;

pub const ID: &str = "ValidationProviderMissing";

const APPLICATION: [&str; 2] = [
    "org.springframework.boot.autoconfigure.SpringBootApplication",
    "org.springframework.boot.autoconfigure.EnableAutoConfiguration",
];
/// A parameter Spring fills and then hands to its validator.
const FILLED: [&str; 5] = ["RequestBody", "RequestPart", "ModelAttribute", "Payload", "Argument"];
const HANDLERS: [&str; 2] = ["Controller", "RestController"];
/// The code sets up a validator of its own, or is deployed to a server that may bring the provider.
const SILENCED_BY: [&str; 9] = [
    "SpringBootServletInitializer",
    "LocalValidatorFactoryBean",
    "OptionalValidatorFactoryBean",
    "ValidationProvider",
    "SmartValidator",
    "org.springframework.validation.Validator",
    "org.springframework.validation.*",
    "setValidator(",
    "addValidators(",
];
const BOOT: &str = "org/springframework/boot/SpringApplication.class";
/// In Spring Framework from version 6 on, which reads the `jakarta` annotations.
const SPRING_6: &str = "org/springframework/aot/AotDetector.class";
const JAKARTA: &str = "META-INF/services/jakarta.validation.spi.ValidationProvider";
const JAVAX: &str = "META-INF/services/javax.validation.spi.ValidationProvider";

#[derive(Default)]
struct Seen {
    applications: Vec<Finding>,
    /// Where something asks for validation: the file, the line and the method, for the message.
    asked: Vec<(String, usize, String)>,
    constrained: bool,
    silenced: bool,
}

#[derive(Default)]
pub struct ValidationProviderMissing(Mutex<Seen>);

/// What the class path of the application holds, as far as this rule asks.
#[derive(Default)]
struct Held {
    boot: bool,
    spring_6: bool,
    jakarta: bool,
    /// The entry with a provider for `javax.validation`.
    javax: Option<String>,
}

impl Held {
    /// `None` when an entry that is there cannot be read: it may hold the provider.
    fn of(entries: &[std::path::PathBuf]) -> Option<Held> {
        let mut held = Held::default();
        for entry in entries.iter().filter(|entry| entry.exists()) {
            let [boot, spring_6, jakarta, javax] = held_names(entry, [BOOT, SPRING_6, JAKARTA, JAVAX])?;
            held.boot |= boot;
            held.spring_6 |= spring_6;
            held.jakarta |= jakarta;
            if javax && held.javax.is_none() {
                held.javax = entry.file_name().map(|name| name.to_string_lossy().into_owned());
            }
        }
        Some(held)
    }

    /// Why Spring finds no provider; `None` when it finds one, or when this is no Spring Boot class path.
    fn problem(&self) -> Option<String> {
        if !self.boot {
            return None;
        }
        match (self.spring_6, self.jakarta, &self.javax) {
            (true, false, Some(old)) => Some(format!(
                "`{old}` only provides `javax.validation`, and this Spring version looks for a `jakarta.validation` \
                 provider"
            )),
            (true, false, None) | (false, _, None) => {
                Some("its runtime class path has no Bean Validation provider".to_string())
            }
            _ => None,
        }
    }
}

fn held_names<const N: usize>(entry: &Path, wanted: [&str; N]) -> Option<[bool; N]> {
    if entry.is_dir() {
        return Some(wanted.map(|name| entry.join(name).is_file()));
    }
    if entry.extension().is_none_or(|extension| extension != "jar") {
        return Some([false; N]);
    }
    let file = std::fs::File::open(entry).ok()?;
    let archive = zip::ZipArchive::new(std::io::BufReader::new(file)).ok()?;
    Some(wanted.map(|name| archive.index_for_name(name).is_some()))
}

fn carries(file: &SourceFile, node: Node, wanted: &[&str]) -> bool {
    annotation_names(file, node)
        .iter()
        .any(|written| wanted.contains(&simple(written)))
}

fn has_constraint(file: &SourceFile, scope: &FileScope, node: Node) -> bool {
    annotation_names(file, node)
        .iter()
        .any(|written| constraint(scope, written).is_some())
}

/// The method of a parameter that Spring would check if it had a validator.
fn asks<'f>(file: &'f SourceFile, scope: &FileScope, parameter: Node) -> Option<&'f str> {
    let method = parent(parameter)
        .and_then(parent)
        .filter(|owner| owner.kind() == "method_declaration")?;
    let class = parent(method).and_then(parent)?;
    let valid = marked(file, scope, parameter, &CASCADE);
    let filled = (valid || marked(file, scope, parameter, &[VALIDATED]))
        && (carries(file, parameter, &FILLED) || carries(file, class, &HANDLERS));
    let intercepted = marked(file, scope, class, &[VALIDATED])
        && !marked(file, scope, class, &[PROPERTIES])
        && (valid || has_constraint(file, scope, parameter));
    (filled || intercepted)
        .then(|| method.child_by_field_name("name").map(|name| file.text_of(name)))
        .flatten()
}

fn message(problem: &str, asked: &[(String, usize, String)]) -> String {
    let (_, _, method) = &asked[0];
    let more = match asked.len() {
        1 => String::new(),
        2 => " and 1 more parameter".to_string(),
        count => format!(" and {} more parameters", count - 1),
    };
    format!(
        "Nothing checks the validation annotations of this application, for example on a parameter of `{method}`{more}: \
         {problem}, and Spring starts without one. Add `spring-boot-starter-validation`."
    )
}

impl FileRule for ValidationProviderMissing {
    fn id(&self) -> &'static str {
        ID
    }
    fn needs_project(&self) -> bool {
        true
    }
    fn check(&self, _file: &SourceFile, _out: &mut Vec<Finding>) {}
    fn check_in(&self, file: &SourceFile, project: &Project, _out: &mut Vec<Finding>) {
        let Some(project) = project.downcast_ref::<JavaProject>() else {
            return;
        };
        if project.request.text("--main-classpath").is_none() || !in_main(project, &file.path) {
            return;
        }
        let silenced = SILENCED_BY.iter().any(|name| file.text.contains(name));
        let boots = file.text.contains("SpringApplication");
        if !silenced && !boots && !file.text.contains("validat") {
            return;
        }
        let scope = FileScope::of(file);
        let mut found = Seen {
            silenced,
            ..Seen::default()
        };
        walk(file.tree.root_node(), |node| match node.kind() {
            "class_declaration" if boots && marked(file, &scope, node, &APPLICATION) => {
                if let Some(name) = node.child_by_field_name("name") {
                    report(&mut found.applications, file, name, ID, String::new());
                }
            }
            "formal_parameter" => {
                found.constrained |= has_constraint(file, &scope, node);
                if let Some(method) = asks(file, &scope, node) {
                    found
                        .asked
                        .push((file.path.clone(), node.start_position().row, method.to_string()));
                }
            }
            "field_declaration" | "method_declaration" => found.constrained |= has_constraint(file, &scope, node),
            _ => {}
        });
        if let Ok(mut seen) = self.0.lock() {
            seen.applications.append(&mut found.applications);
            seen.asked.append(&mut found.asked);
            seen.constrained |= found.constrained;
            seen.silenced |= found.silenced;
        }
    }
    fn finish(&self, project: &Project, out: &mut Vec<Finding>) {
        let Ok(mut held_back) = self.0.lock() else { return };
        let mut seen = std::mem::take(&mut *held_back);
        let Some(project) = project.downcast_ref::<JavaProject>() else {
            return;
        };
        if seen.silenced || !seen.constrained || seen.asked.is_empty() || seen.applications.is_empty() {
            return;
        }
        let entries = project.request.paths("--main-classpath");
        let Some(problem) = Held::of(&entries).and_then(|held| held.problem()) else {
            return;
        };
        seen.asked.sort();
        seen.applications
            .sort_by(|one, other| (&one.file, one.line).cmp(&(&other.file, other.line)));
        if let Some(mut finding) = seen.applications.into_iter().next() {
            finding.message = message(&problem, &seen.asked);
            out.push(finding);
        }
    }
}
