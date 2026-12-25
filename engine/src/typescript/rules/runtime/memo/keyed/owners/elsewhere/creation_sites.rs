//! Ported from `elsewhere/creation-sites.mts`: every place in the program that creates a class or calls a factory.
use super::calls::{called_by, is_child};
use crate::typescript::rules::effects::flow::is_class_like;
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::program_index::nodes::descendants;
use crate::typescript::rules::program_index::{project_sources, root_of};
use crate::typescript::rules::typed::types::{Types, is_declaration_file};
use crate::typescript::typed::design::syntax::is_type_node;
use crate::typescript::types::nodes::parse_handle;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::kind as k;
use regex::Regex;
use std::sync::LazyLock;

static TEST_PATH: LazyLock<Regex> = LazyLock::new(|| {
    let folders = "(?:^|/)(?:tests?|__tests__|__mocks__|test-support|e2e|fixtures|__fixtures__|bench|benchmarks?)/";
    Regex::new(&format!(r"{folders}|[.-](?:test|spec|perf|bench)\.[^/]+$")).expect("pattern")
});
static NO_PATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\s\S]").expect("pattern"));
const MEMBERS: [u32; 5] = [
    k::METHOD_DECLARATION,
    k::METHOD_SIGNATURE,
    k::PROPERTY_ASSIGNMENT,
    k::PROPERTY_DECLARATION,
    k::PROPERTY_SIGNATURE,
];
const MOST_FILES_WITH_A_MEMBER: usize = 300;
const MENTIONS: [u32; 7] = [
    k::QUALIFIED_NAME,
    k::IMPORT_CLAUSE,
    k::EXPORT_ASSIGNMENT,
    k::IMPORT_SPECIFIER,
    k::EXPORT_SPECIFIER,
    k::BINDING_ELEMENT,
    k::PROPERTY_ACCESS_EXPRESSION,
];

/// Where a maker is used: the calls that create it and the classes that extend it.
#[derive(Default)]
pub struct Places {
    pub creations: Vec<At>,
    pub subclasses: Vec<At>,
}

/// The names a maker goes by: its own, and that of its module for default imports.
struct Names {
    own: String,
    module: String,
    is_member: bool,
}

/// What a use of the name of a maker has to be declared by to stand for it.
struct Maker {
    handle: String,
    is_member: bool,
    /// The members of the types that the class or the object of a member keeps to.
    promised: Vec<String>,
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

fn member_of(maker: &At) -> Option<At> {
    let near = [Some(maker.clone()), maker.parent()];
    near.into_iter()
        .flatten()
        .filter(|_| !is_class_like(maker.kind()))
        .find(|node| MEMBERS.contains(&node.kind()))
}

fn name_of_maker(maker: &At) -> Option<String> {
    if let Some(name) = member_of(maker).and_then(|member| member.child("name")?.identifier()) {
        return Some(name);
    }
    if is_class_like(maker.kind()) || maker.is(k::FUNCTION_DECLARATION) {
        return maker.child("name")?.identifier();
    }
    maker
        .parent()
        .filter(|parent| parent.is(k::VARIABLE_DECLARATION))?
        .child("name")?
        .identifier()
}

fn module_name_of(file: &str) -> &str {
    let (folder, last) = file.rsplit_once('/').unwrap_or(("", file));
    let name = last.rsplit_once('.').map_or(last, |(name, _)| name);
    if name == "index" {
        folder.rsplit('/').next().unwrap_or("")
    } else {
        name
    }
}

fn is_renamed(parent: &At) -> bool {
    (parent.is(k::EXPORT_SPECIFIER) || parent.is(k::BINDING_ELEMENT)) && parent.child("propertyName").is_some()
}

fn is_mention(parent: &At) -> bool {
    let compared = || {
        parent
            .child("operatorToken")
            .is_some_and(|operator| operator.is(k::INSTANCE_OF_KEYWORD))
    };
    is_type_node(parent.kind()) || MENTIONS.contains(&parent.kind()) || (parent.is(k::BINARY_EXPRESSION) && compared())
}

fn is_handed_on(reference: &At, maker: &At) -> bool {
    let Some(parent) = reference.parent() else { return false };
    let names_member = || MEMBERS.contains(&parent.kind()) && is_child(&parent, "name", reference);
    let declared = parent.same(maker) || maker.parent().is_some_and(|holder| holder.same(&parent)) || names_member();
    let inherited = || parent.parent().is_some_and(|clause| clause.is(k::HERITAGE_CLAUSE));
    let specialised = parent.is(k::EXPRESSION_WITH_TYPE_ARGUMENTS) && !inherited();
    specialised || is_renamed(&parent) || !(is_mention(&parent) || declared)
}

/// `subclassBy`: the class that extends the maker at this reference.
fn subclass_by(reference: &At) -> Option<At> {
    let clause = reference
        .parent()
        .filter(|parent| parent.is(k::EXPRESSION_WITH_TYPE_ARGUMENTS))?
        .parent()?;
    let extends = clause.is(k::HERITAGE_CLAUSE) && !clause.table.data_bit(clause.index, 24);
    clause.parent().filter(|class| extends && is_class_like(class.kind()))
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
    let own_module = module.is_some_and(|module| module_name_of(&module) == names.module);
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

fn references_to(types: &mut Types, names: &Names, owner: &str) -> Vec<At> {
    let mentions = |path: &String| {
        std::fs::read_to_string(path).is_ok_and(|text| text.contains(&names.own) || text.contains(&names.module))
    };
    let files: Vec<String> = project_sources(types, &NO_PATH)
        .into_iter()
        .filter(|file| !is_test_beside(file, owner) && mentions(file))
        .collect();
    let mut found = Vec::new();
    if names.is_member && files.len() > MOST_FILES_WITH_A_MEMBER {
        return found;
    }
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

/// `contractsOf`: the types that the class or the object literal of a member keeps to.
fn contracts_of(types: &mut Types, member: &At) -> Vec<Type> {
    let Some(holder) = member.parent() else {
        return Vec::new();
    };
    if holder.is(k::OBJECT_LITERAL_EXPRESSION) {
        return types.contextual_type_at(&holder.handle()).into_iter().collect();
    }
    let kept_to = holder
        .listed("heritageClauses")
        .into_iter()
        .flat_map(|clause| clause.listed("types"));
    kept_to
        .filter_map(|base| types.type_at_handle(&base.handle()))
        .collect()
}

fn is_signature(declaration: &str) -> bool {
    let signed = |kind: u32| kind == k::METHOD_SIGNATURE || kind == k::FUNCTION_TYPE;
    parse_handle(declaration)
        .is_some_and(|(_, kind, path)| signed(kind) && !is_declaration_file(path) && !path.contains("/node_modules/"))
}

impl Maker {
    fn read(types: &mut Types, maker: &At, name: &str) -> Self {
        let member = member_of(maker);
        let contracts = member
            .as_ref()
            .map(|member| contracts_of(types, member))
            .unwrap_or_default();
        let kept_to = contracts.iter().filter_map(|contract| types.property(contract, name));
        let promised = kept_to.flat_map(|property| property.declarations.clone()).collect();
        Maker {
            handle: maker.handle(),
            is_member: member.is_some(),
            promised,
        }
    }

    fn is_declared_by(&self, types: &mut Types, declaration: &str) -> bool {
        if self.handle == declaration || self.promised.iter().any(|promised| promised == declaration) {
            return true;
        }
        if self.promised.is_empty() {
            return false;
        }
        let holder = At::of(types, declaration)
            .and_then(|node| node.parent())
            .map(|parent| parent.handle());
        holder.is_some_and(|holder| self.promised.contains(&holder))
    }

    fn fits(&self, types: &mut Types, found: &Type) -> bool {
        let own = types.type_at_handle(&self.handle);
        self.promised.is_empty() || own.is_none_or(|own| types.is_assignable(&own, found))
    }

    /// `isMaker` and `mayBeMaker`: whether the reference stands for the maker, `None` when it can't.
    fn stands_at(&self, types: &mut Types, reference: &At) -> Option<bool> {
        let kind = types.type_at_handle(&reference.handle())?;
        let declarations = types
            .symbol(&kind)
            .map(|symbol| symbol.declarations.clone())
            .unwrap_or_default();
        if declarations
            .iter()
            .any(|declaration| self.is_declared_by(types, declaration))
        {
            return Some(true);
        }
        let unknown = declarations.is_empty() && called_by(reference).is_some();
        let signed = |types: &mut Types| declarations.iter().any(|each| is_signature(each)) && self.fits(types, &kind);
        (self.is_member && (unknown || signed(types))).then_some(false)
    }
}

/// `placesOf`: `None` when nobody in view creates or extends it, or it is handed on as a value.
pub fn places_of(types: &mut Types, maker: &At) -> Option<Places> {
    let own = name_of_maker(maker)?;
    let wanted = Maker::read(types, maker, &own);
    let names = Names {
        own,
        module: module_name_of(&maker.path).to_string(),
        is_member: wanted.is_member,
    };
    let mut places = Places::default();
    let mut found = false;
    for reference in references_to(types, &names, &maker.path) {
        let (creation, subclass) = (called_by(&reference), subclass_by(&reference));
        if creation.is_none() && subclass.is_none() && !is_handed_on(&reference, maker) {
            continue;
        }
        let Some(exact) = wanted.stands_at(types, &reference) else {
            continue;
        };
        found |= exact;
        match (creation, subclass) {
            (Some(creation), _) => places.creations.push(creation),
            (None, subclass) => places.subclasses.push(subclass?),
        }
    }
    (found && types.refused.is_none()).then_some(places)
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
