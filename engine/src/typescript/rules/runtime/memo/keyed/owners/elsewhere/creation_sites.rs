//! Ported from `elsewhere/creation-sites.mts`: every place in the program that creates a class or calls a factory.
use super::calls::called_by;
use crate::typescript::rules::effects::flow::is_class_like;
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::program_index::nodes::descendants;
use crate::typescript::rules::program_index::{project_sources, root_of};
use crate::typescript::rules::typed::types::Types;
use crate::typescript::typed::design::syntax::is_type_node;
use crate::typescript::types::tables::kind as k;
use regex::Regex;
use std::sync::LazyLock;

static TEST_PATH: LazyLock<Regex> = LazyLock::new(|| {
    let folders = "(?:^|/)(?:tests?|__tests__|__mocks__|test-support|e2e|fixtures|__fixtures__|bench|benchmarks?)/";
    Regex::new(&format!(r"{folders}|[.-](?:test|spec|perf|bench)\.[^/]+$")).expect("pattern")
});
static NO_PATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\s\S]").expect("pattern"));
const MENTIONS: [u32; 7] = [
    k::QUALIFIED_NAME,
    k::IMPORT_CLAUSE,
    k::EXPORT_ASSIGNMENT,
    k::IMPORT_SPECIFIER,
    k::EXPORT_SPECIFIER,
    k::BINDING_ELEMENT,
    k::PROPERTY_ACCESS_EXPRESSION,
];

/// The names a maker goes by: its own, and that of its module for default imports.
struct Names {
    own: String,
    module: String,
}

/// `isTestBeside`: the part of a path that it does not share with the folder of the owner names a test.
fn is_test_beside(file: &str, owner: &str) -> bool {
    let folders: Vec<&str> = owner.rsplit_once('/').map(|(folder, _)| folder.split('/').collect()).unwrap_or_default();
    let shared = file.split('/').zip(folders).take_while(|(part, folder)| part == folder).count();
    TEST_PATH.is_match(&file.split('/').skip(shared).collect::<Vec<_>>().join("/"))
}

fn name_of_maker(maker: &At) -> Option<String> {
    if is_class_like(maker.kind()) || maker.is(k::FUNCTION_DECLARATION) {
        return maker.child("name")?.identifier();
    }
    maker.parent().filter(|parent| parent.is(k::VARIABLE_DECLARATION))?.child("name")?.identifier()
}

fn module_name_of(file: &str) -> &str {
    let (folder, last) = file.rsplit_once('/').unwrap_or(("", file));
    let name = last.rsplit_once('.').map_or(last, |(name, _)| name);
    if name == "index" { folder.rsplit('/').next().unwrap_or("") } else { name }
}

fn is_renamed(parent: &At) -> bool {
    (parent.is(k::EXPORT_SPECIFIER) || parent.is(k::BINDING_ELEMENT)) && parent.child("propertyName").is_some()
}

fn is_mention(parent: &At) -> bool {
    let compared = || parent.child("operatorToken").is_some_and(|operator| operator.is(k::INSTANCE_OF_KEYWORD));
    is_type_node(parent.kind()) || MENTIONS.contains(&parent.kind()) || (parent.is(k::BINARY_EXPRESSION) && compared())
}

fn is_handed_on(reference: &At, maker: &At) -> bool {
    let Some(parent) = reference.parent() else { return false };
    let declared = parent.same(maker) || maker.parent().is_some_and(|holder| holder.same(&parent));
    parent.is(k::EXPRESSION_WITH_TYPE_ARGUMENTS) || is_renamed(&parent) || !(is_mention(&parent) || declared)
}

fn reference_of(name: At) -> At {
    let access = name.parent().filter(|parent| parent.is(k::PROPERTY_ACCESS_EXPRESSION));
    access.filter(|access| access.child("name").is_some_and(|child| child.same(&name))).unwrap_or(name)
}

/// The names an import statement gives the maker.
fn imported_names(statement: &At, names: &Names) -> Vec<String> {
    let Some(clause) = statement.child("importClause") else { return Vec::new() };
    let module = statement.child("moduleSpecifier").filter(|module| module.is(k::STRING_LITERAL)).and_then(|module| module.text());
    let own_module = module.is_some_and(|module| module_name_of(&module) == names.module);
    let bindings = clause.child("namedBindings").filter(|bindings| bindings.is(k::NAMED_IMPORTS));
    let elements = bindings.map(|bindings| bindings.listed("elements")).unwrap_or_default();
    let renamed = elements.iter().filter(|element| element.child("propertyName").and_then(|name| name.text()).as_ref() == Some(&names.own));
    let default = clause.child("name").filter(|_| own_module);
    default.into_iter().chain(renamed.filter_map(|element| element.child("name"))).filter_map(|name| name.text()).collect()
}

fn names_in(root: &At, names: &Names) -> Vec<At> {
    let imports = root.listed("statements").into_iter().filter(|statement| statement.is(k::IMPORT_DECLARATION));
    let mut wanted: Vec<String> = imports.flat_map(|statement| imported_names(&statement, names)).collect();
    wanted.push(names.own.clone());
    let named = |node: &At| node.identifier().is_some_and(|text| wanted.contains(&text));
    descendants(root).into_iter().filter(named).map(reference_of).collect()
}

fn references_to(types: &mut Types, names: &Names, owner: &str) -> Vec<At> {
    let mentions =
        |path: &String| std::fs::read_to_string(path).is_ok_and(|text| text.contains(&names.own) || text.contains(&names.module));
    let files: Vec<String> =
        project_sources(types, &NO_PATH).into_iter().filter(|file| !is_test_beside(file, owner) && mentions(file)).collect();
    let mut found = Vec::new();
    for file in files {
        let kept = types.session.has_table(&file) || file == types.file();
        let Some(root) = root_of(types, &file) else { break };
        found.extend(names_in(&root, names));
        if !kept {
            types.session.release_table(&file);
        }
    }
    found
}

fn is_named_by(types: &mut Types, reference: &At, maker: &str) -> bool {
    let kind = types.type_at_handle(&reference.handle());
    let symbol = kind.and_then(|kind| types.symbol(&kind));
    symbol.is_some_and(|symbol| symbol.declarations.iter().any(|declaration| declaration == maker))
}

/// `creationsOf`: `None` when nobody in view creates it or it is handed on as a value.
pub fn creations_of(types: &mut Types, maker: &At) -> Option<Vec<At>> {
    let names = Names { own: name_of_maker(maker)?, module: module_name_of(&maker.path).to_string() };
    let handle = maker.handle();
    let mut creations = Vec::new();
    for reference in references_to(types, &names, &maker.path) {
        let creation = called_by(&reference);
        if (creation.is_none() && !is_handed_on(&reference, maker)) || !is_named_by(types, &reference, &handle) {
            continue;
        }
        creations.push(creation?);
    }
    (!creations.is_empty() && types.refused.is_none()).then_some(creations)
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
