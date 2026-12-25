//! Ported from `elsewhere/creation-sites.mts`: the references in the program that go by the name of a maker.
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::program_index::nodes::descendants;
use crate::typescript::rules::program_index::{project_sources, root_of};
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::kind as k;
use regex::Regex;
use std::any::TypeId;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::LazyLock;

static TEST_PATH: LazyLock<Regex> = LazyLock::new(|| {
    let folders = "(?:^|/)(?:tests?|__tests__|__mocks__|test-support|e2e|fixtures|__fixtures__|bench|benchmarks?)/";
    Regex::new(&format!(r"{folders}|[.-](?:test|spec|perf|bench)\.[^/]+$")).expect("pattern")
});
static NO_PATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\s\S]").expect("pattern"));
const MOST_FILES_WITH_A_MEMBER: usize = 300;

/// The names a maker goes by: its own, and that of its module for default imports.
pub struct Names {
    pub own: String,
    pub module: String,
    pub is_member: bool,
}

/// `isTestBeside`: the part of a path that it does not share with the folder of the owner names a test.
fn is_test_beside(file: &str, owner: &str) -> bool {
    let folders: Vec<&str> = owner
        .rsplit_once('/')
        .map(|(folder, _)| folder.split('/').collect())
        .unwrap_or_default();
    let shared = file
        .split('/')
        .zip(folders)
        .take_while(|(part, folder)| part == folder)
        .count();
    TEST_PATH.is_match(&file.split('/').skip(shared).collect::<Vec<_>>().join("/"))
}

pub fn module_name_of(file: &str) -> &str {
    let (folder, last) = file.rsplit_once('/').unwrap_or(("", file));
    let name = last.rsplit_once('.').map_or(last, |(name, _)| name);
    if name == "index" {
        folder.rsplit('/').next().unwrap_or("")
    } else {
        name
    }
}

fn reference_of(name: At) -> At {
    let access = name.parent().filter(|parent| parent.is(k::PROPERTY_ACCESS_EXPRESSION));
    access
        .filter(|access| access.child("name").is_some_and(|child| child.same(&name)))
        .unwrap_or(name)
}

/// The names an import statement gives the maker.
fn imported_names(statement: &At, names: &Names) -> Vec<String> {
    let Some(clause) = statement.child("importClause") else {
        return Vec::new();
    };
    let module = statement
        .child("moduleSpecifier")
        .filter(|module| module.is(k::STRING_LITERAL))
        .and_then(|module| module.text());
    let own_module = !names.is_member && module.is_some_and(|module| module_name_of(&module) == names.module);
    let bindings = clause
        .child("namedBindings")
        .filter(|bindings| bindings.is(k::NAMED_IMPORTS));
    let elements = bindings.map(|bindings| bindings.listed("elements")).unwrap_or_default();
    let renamed = elements
        .iter()
        .filter(|element| element.child("propertyName").and_then(|name| name.text()).as_ref() == Some(&names.own));
    let default = clause.child("name").filter(|_| own_module);
    default
        .into_iter()
        .chain(renamed.filter_map(|element| element.child("name")))
        .filter_map(|name| name.text())
        .collect()
}

fn names_in(root: &At, names: &Names) -> Vec<At> {
    let imports = root
        .listed("statements")
        .into_iter()
        .filter(|statement| statement.is(k::IMPORT_DECLARATION));
    let mut wanted: Vec<String> = imports
        .flat_map(|statement| imported_names(&statement, names))
        .collect();
    wanted.push(names.own.clone());
    let named = |node: &At| node.identifier().is_some_and(|text| wanted.contains(&text));
    descendants(root).into_iter().filter(named).map(reference_of).collect()
}

/// The files of the program whose text holds a word, looked up once for the run.
#[derive(Default)]
struct WordFiles(HashMap<String, Rc<HashSet<String>>>);

fn files_with(types: &mut Types, word: &str) -> Rc<HashSet<String>> {
    let sources = project_sources(types, &NO_PATH);
    let kept = types
        .stores
        .entry(TypeId::of::<WordFiles>())
        .or_insert_with(|| Box::new(WordFiles::default()));
    let Some(WordFiles(known)) = kept.downcast_mut::<WordFiles>() else {
        return Rc::default();
    };
    let read = |file: &String| std::fs::read_to_string(file).is_ok_and(|text| text.contains(word));
    Rc::clone(
        known
            .entry(word.to_string())
            .or_insert_with(|| Rc::new(sources.into_iter().filter(read).collect())),
    )
}

/// The references by the name of the last member that was looked up: many makers can share one name.
#[derive(Default)]
pub struct MemberNames {
    name: String,
    files: HashMap<String, Vec<At>>,
}

impl MemberNames {
    fn files_of(&mut self, name: &str) -> &mut HashMap<String, Vec<At>> {
        if self.name != name {
            self.name = name.to_string();
            self.files.clear();
        }
        &mut self.files
    }
}

/// The references of one file, whose tree is let go again when nothing else has read it.
fn references_in(types: &mut Types, file: &str, names: &Names) -> Option<Vec<At>> {
    let kept = types.session.has_table(file) || file == types.file();
    let found = names_in(&root_of(types, file)?, names);
    if !kept {
        types.session.release_table(file);
    }
    Some(found)
}

pub fn references_to(types: &mut Types, names: &Names, owner: &str, members: &mut MemberNames) -> Vec<At> {
    let own = files_with(types, &names.own);
    let module = if names.is_member {
        None
    } else {
        Some(files_with(types, &names.module))
    };
    let mentions = |file: &String| own.contains(file) || module.as_ref().is_some_and(|files| files.contains(file));
    let files: Vec<String> = project_sources(types, &NO_PATH)
        .into_iter()
        .filter(|file| !is_test_beside(file, owner) && mentions(file))
        .collect();
    let mut found = Vec::new();
    if names.is_member && files.len() > MOST_FILES_WITH_A_MEMBER {
        return found;
    }
    for file in files {
        let known = members.files_of(if names.is_member { &names.own } else { "" });
        if let Some(known) = known.get(&file) {
            found.extend(known.iter().cloned());
            continue;
        }
        let Some(read) = references_in(types, &file, names) else {
            break;
        };
        if names.is_member {
            known.insert(file, read.clone());
        }
        found.extend(read);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::{is_test_beside, module_name_of};

    #[test]
    fn a_test_folder_counts_only_beyond_the_folder_of_the_owner() {
        assert!(is_test_beside("/p/src/a.test.ts", "/p/src/owner.ts"));
        assert!(is_test_beside("/p/tests/a.ts", "/p/src/owner.ts"));
        assert!(!is_test_beside("/tests/p/src/a.ts", "/tests/p/src/owner.ts"));
        assert!(!is_test_beside("/p/src/latest.ts", "/p/src/owner.ts"));
    }

    #[test]
    fn an_index_file_goes_by_the_name_of_its_folder() {
        assert_eq!(module_name_of("/p/users/index.ts"), "users");
        assert_eq!(module_name_of("./owner.js"), "owner");
        assert_eq!(module_name_of("owner"), "owner");
    }
}
