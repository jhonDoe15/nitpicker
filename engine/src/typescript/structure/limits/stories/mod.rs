//! `component-story-missing`: the components without a story, in the packages that have Storybook. It is enforced
//! when more than half of the component files of the live project have one.
pub mod components;

use super::parsed::{Read, of_file};
use crate::project::exceptions::Exceptions;
use crate::project::exceptions::sentence::Entry;
use crate::project::limits::{ComponentStory, LIMITS, fill, followed_by};
use crate::project::rows::Row;
use crate::typescript::runner::Project;
use crate::typescript::runner::manifest::Manifest;
use components::{Component, components};
use regex::Regex;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

const EXTENSIONS: [&str; 5] = ["tsx", "js", "jsx", "mjs", "cjs"];
const STORY_FOLDERS: [&str; 2] = ["__stories__", "stories"];
static STORIES: LazyLock<&ComponentStory> = LazyLock::new(|| &LIMITS.files.component_story);
static STORY: LazyLock<Regex> = LazyLock::new(|| {
    let extensions = crate::typescript::EXTENSIONS.join("|");
    Regex::new(&format!(r"^(.+)\.(?:stories|story)\.(?:{extensions})$")).expect("the name of a story")
});

fn split(file: &str) -> (&str, &str) {
    file.rsplit_once('/').unwrap_or(("", file))
}

/// What a file is called: its name, or that of its folder for an index file.
fn stem(file: &str) -> &str {
    let (folder, name) = split(file);
    if !name.starts_with("index.") {
        return name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    }
    if folder.is_empty() { "." } else { split(folder).1 }
}

struct ComponentFile<'p> {
    file: &'p str,
    /// The folder of its package.
    package: String,
    components: Cow<'p, [Component]>,
}

impl ComponentFile<'_> {
    fn names(&self) -> impl Iterator<Item = &str> {
        self.components
            .iter()
            .map(|component| component.name.as_deref().unwrap_or(stem(self.file)))
    }
}

struct Scan<'p> {
    files: Vec<ComponentFile<'p>>,
    /// The package of each story, and what it is a story of.
    stories: HashSet<(String, &'p str)>,
}

impl Scan<'_> {
    fn has_story(&self, file: &ComponentFile) -> bool {
        let has = |name: &str| {
            self.stories
                .iter()
                .any(|(package, story)| *package == file.package && *story == name)
        };
        has(stem(file.file)) || file.names().any(has)
    }
}

/// The nearest folder above a file with a `package.json`, else the project's.
struct Packages<'p> {
    project: &'p Project,
    known: HashMap<String, bool>,
}

impl Packages<'_> {
    fn of(&mut self, file: &str) -> String {
        let mut folder = split(file).0;
        while !folder.is_empty() {
            let manifest = self.project.root.join(folder).join("package.json");
            if *self
                .known
                .entry(folder.to_string())
                .or_insert_with(|| manifest.exists())
            {
                return folder.to_string();
            }
            folder = split(folder).0;
        }
        String::new()
    }
}

fn is_candidate(file: &str, exceptions: &Exceptions) -> bool {
    let (folder, name) = split(file);
    name.rsplit_once('.')
        .is_some_and(|(_, extension)| EXTENSIONS.contains(&extension))
        && !folder.split('/').any(|folder| STORY_FOLDERS.contains(&folder))
        && !exceptions.excepts(&STORIES.rule, &[file])
}

/// The component files and the stories of a project. `read` holds what is already known of its files.
fn scan<'p>(project: &'p Project, read: Option<&'p Read>, exceptions: &Exceptions) -> Result<Scan<'p>, String> {
    let mut packages = Packages {
        project,
        known: HashMap::new(),
    };
    let mut found = Scan {
        files: Vec::new(),
        stories: HashSet::new(),
    };
    for file in project.code_files(&project.layout.source_roots) {
        if !project.layout.is_source_file(file) {
            continue;
        }
        if let Some(story) = STORY.captures(split(file).1) {
            let of = story.get(1).expect("a name").as_str();
            found.stories.insert((packages.of(file), of));
            continue;
        }
        if !is_candidate(file, exceptions) {
            continue;
        }
        let components = match read {
            Some(read) => read[file]
                .as_ref()
                .map_or(Cow::default(), |facts| Cow::from(&facts.components)),
            None => Cow::Owned(of_file(project, file, components)?.unwrap_or_default()),
        };
        if !components.is_empty() {
            found.files.push(ComponentFile {
                file,
                package: packages.of(file),
                components,
            });
        }
    }
    Ok(found)
}

fn has_storybook(project: &Project, package: &str) -> bool {
    let is_storybook = |name: &str| name == "storybook" || name.len() > 11 && name.starts_with("@storybook/");
    let manifest = Manifest::read(&project.root.join(package));
    manifest.is_some_and(|manifest| {
        let mut names = manifest.names("dependencies").chain(manifest.names("devDependencies"));
        names.any(is_storybook)
    })
}

/// The packages with Storybook, and whether more than half of their component files have a story.
fn scope(project: &Project, scan: &Scan) -> (HashSet<String>, bool) {
    let packages: HashSet<&str> = scan.files.iter().map(|file| &*file.package).collect();
    let packages = packages.into_iter().filter(|package| has_storybook(project, package));
    let packages: HashSet<String> = packages.map(String::from).collect();
    let scoped = || scan.files.iter().filter(|file| packages.contains(&file.package));
    let with_story = scoped().filter(|file| scan.has_story(file)).count();
    let enforced = with_story * 2 > scoped().count();
    (packages, enforced)
}

fn of_components(component_file: &ComponentFile, enforced: bool) -> Vec<Row> {
    let file = component_file.file;
    let (stem, extension) = (stem(file), file.rsplit_once('.').map_or("", |(_, extension)| extension));
    let has_stem = component_file.names().any(|name| name == stem);
    let folder = &file[..file.len() - split(file).1.len()];
    let ComponentStory {
        rule,
        found,
        unenforced,
    } = *STORIES;
    let entry = Entry {
        rule,
        path: file,
        ..Entry::default()
    };
    let exception = entry.sentence();
    let row = |(name, component): (&str, &Component)| {
        let story = format!("{folder}{}.stories.{extension}", if has_stem { stem } else { name });
        let filled = fill(
            if enforced { found } else { unenforced },
            &[("story", &story), ("name", name)],
        );
        let message = followed_by(&filled.message, Some(&exception));
        let identity = format!("{rule}:{name}");
        let row = if enforced {
            Row::enforceable(rule, file, identity, message)
        } else {
            Row::descriptive(rule, file, identity, message)
        };
        let row = row.line(component.line);
        row.allowed_form(filled.form.expect("a way out"))
    };
    component_file
        .names()
        .zip(component_file.components.iter())
        .map(row)
        .collect()
}

pub fn rows(project: &Project, read: &Read, exceptions: &Exceptions) -> Result<Vec<Row>, String> {
    let current = scan(project, Some(read), exceptions)?;
    let live = project.live();
    let (packages, enforced) = if std::ptr::eq(live, project) {
        scope(project, &current)
    } else {
        scope(live, &scan(live, None, exceptions)?)
    };
    let missing = (current.files.iter())
        .filter(|file| packages.contains(&file.package))
        .filter(|file| !current.has_story(file));
    Ok(missing.flat_map(|file| of_components(file, enforced)).collect())
}
