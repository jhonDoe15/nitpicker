//! `no-service-locator`: a service is looked up in a dependency-injection container (inversify, tsyringe, typedi,
//! awilix, NestJS `ModuleRef` and application context), directly or through a project helper, outside the
//! composition root. Runs only in programs that import one of those containers.
mod container_apis;
mod lookup_sites;
mod registrations;
mod shapes;
mod summaries;

use crate::typescript::rules::Context;
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::{Types, is_declaration_file};
use crate::typescript::types::nodes::ROOT;
use crate::typescript::types::tables::kind as k;
use container_apis::{displayed_library, is_lookup_member_name, is_modeled_package, mentions_modeled_package};
use lookup_sites::member_name_node;
use shapes::{FUNCTION_METHODS, name_of, reference_of};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use summaries::{Evidence, Lookup, Summaries};

const RULE: &str = "no-service-locator";
const ALLOWED_FORM: &str = "Take the dependency as a constructor parameter typed with the narrow interface the code needs, or build it in a factory provider (`useFactory`, `toDynamicValue`), and look it up only where the app is composed (the composition root: main, server, or a file listed in \"layout.entryPoints\").";
const FAILURE: &str = "A lookup hides what this code needs from its signature and fails only when it runs, if the registration is missing.";
const WRAPPER_FORM: &str = "Take the dependency as a constructor parameter typed with the narrow interface the code needs, or build it in a factory provider (`useFactory`, `toDynamicValue`), instead of asking a helper for it.";
const PATTERN_HOLDERS: [&str; 3] = ["ArrayPattern", "AssignmentPattern", "RestElement"];
const ASSIGNING: [&str; 3] = ["AssignmentExpression", "ForInStatement", "ForOfStatement"];

pub type Key = (Rc<str>, u32);

pub fn key(node: &At) -> Key {
    (Rc::clone(&node.path), node.index)
}

/// What the run knows about the program: the container packages its own files import, each function's summary
/// and the functions registrations name.
#[derive(Default)]
pub struct Locator {
    packages: Option<Rc<Vec<String>>>,
    pub summaries: HashMap<Key, Option<Rc<Evidence>>>,
    pub registered: Option<HashSet<Key>>,
}

/// The program's own files (no declaration files, nothing from an external library) whose text passes the hint.
pub fn project_sources(types: &mut Types, hint: fn(&str) -> bool) -> Vec<String> {
    types
        .common(hint as usize, |types| read_project_sources(types, hint))
        .to_vec()
}

fn read_project_sources(types: &mut Types, hint: fn(&str) -> bool) -> Vec<String> {
    let hinted = |path: &String| {
        !is_declaration_file(path)
            && std::fs::read(path).is_ok_and(|bytes| hint(&crate::engine::encoding::typescript_lossy(&bytes)))
    };
    let candidates: Vec<String> = types.program_files().into_iter().filter(hinted).collect();
    types.file_origins_ahead(&candidates);
    candidates
        .into_iter()
        .filter(|path| !types.file_origin(path).external_library)
        .collect()
}

/// `importedModules`: the module specifiers of the file's import and re-export statements.
fn imported_modules(root: &At) -> Vec<String> {
    let specifier = |statement: &At| match statement.kind() {
        k::IMPORT_EQUALS_DECLARATION => {
            let reference = statement
                .child("moduleReference")
                .filter(|reference| reference.is(k::EXTERNAL_MODULE_REFERENCE))?;
            Some(
                reference
                    .child("expression")
                    .and_then(|expression| expression.text())
                    .unwrap_or_default(),
            )
        }
        k::IMPORT_DECLARATION | k::EXPORT_DECLARATION => statement
            .child("moduleSpecifier")
            .filter(|specifier| specifier.is(k::STRING_LITERAL))?
            .text(),
        _ => None,
    };
    root.listed("statements").iter().filter_map(specifier).collect()
}

fn modules_of(types: &mut Types, path: &str) -> Vec<String> {
    let table = types.table_of(path);
    table.map_or_default(|table| {
        imported_modules(&At {
            table,
            path: Rc::from(path),
            index: ROOT,
        })
    })
}

/// `containerPackages`: the container packages the program's own files import, in the order they come up.
fn container_packages(types: &mut Types, state: &mut Locator) -> Rc<Vec<String>> {
    if let Some(known) = &state.packages {
        return Rc::clone(known);
    }
    let mut found: Vec<String> = Vec::new();
    for path in project_sources(types, mentions_modeled_package) {
        for module in modules_of(types, &path) {
            if is_modeled_package(&module) && !found.contains(&module) {
                found.push(module);
            }
        }
        if path != types.file() {
            types.session.release_table(&path);
        }
    }
    let found = Rc::new(found);
    state.packages = Some(Rc::clone(&found));
    found
}

fn is_reference_position(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    if parent.is("CallExpression") || parent.is("NewExpression") {
        return parent.nodes("arguments").contains(&node);
    }
    let method = parent.node("property").and_then(|property| property.name());
    parent.is("MemberExpression")
        && parent.node("object") == Some(node)
        && !parent.flag("computed")
        && method.is_some_and(|method| FUNCTION_METHODS.contains(&&*method))
}

/// Whether an object pattern is the target of an assignment (the compiler reads it as an object literal) and
/// not a declaration.
fn is_assignment_target(pattern: Node) -> bool {
    let mut current = pattern;
    while let Some(parent) = current.parent() {
        if ASSIGNING.contains(&parent.kind()) {
            return parent.node("left") == Some(current);
        }
        let holder = if parent.is("Property") {
            parent.parent().filter(|holder| holder.is("ObjectPattern"))
        } else {
            Some(parent).filter(|parent| PATTERN_HOLDERS.contains(&parent.kind()))
        };
        let Some(holder) = holder else { return false };
        current = holder;
    }
    false
}

/// The compiler's kind of the node an ESTree node the rule checks stands for.
fn compiler_kind(node: Node) -> Option<u32> {
    match node.kind() {
        "CallExpression" => Some(k::CALL_EXPRESSION),
        "NewExpression" => Some(k::NEW_EXPRESSION),
        "MemberExpression" => Some(if node.flag("computed") {
            k::ELEMENT_ACCESS_EXPRESSION
        } else {
            k::PROPERTY_ACCESS_EXPRESSION
        }),
        "Identifier" if is_reference_position(node) => Some(k::IDENTIFIER),
        "Property" => {
            let pattern = node.parent().filter(|parent| parent.is("ObjectPattern"))?;
            let assigned = if node.flag("shorthand") {
                k::SHORTHAND_PROPERTY_ASSIGNMENT
            } else {
                k::PROPERTY_ASSIGNMENT
            };
            Some(if is_assignment_target(pattern) {
                assigned
            } else {
                k::BINDING_ELEMENT
            })
        }
        _ => None,
    }
}

fn asked_names(node: &At) -> Vec<String> {
    let member = member_name_node(node).filter(|name| name.text().is_some_and(|text| is_lookup_member_name(&text)));
    let referenced = reference_of(node).and_then(|(target, _)| name_of(&target));
    member.into_iter().chain(referenced).map(|name| name.handle()).collect()
}

fn message(lookup: &Lookup, own: &[String], packages: &[String]) -> String {
    let Evidence { api, file } = &*lookup.evidence;
    let imported: Vec<String> = if lookup.wrapper.is_none() {
        own.iter().chain(packages).cloned().collect()
    } else {
        packages.to_vec()
    };
    let api = format!("{} {}.{}", displayed_library(api, &imported), api.owner, api.member);
    match &lookup.wrapper {
        None => format!("{ALLOWED_FORM} `{api}` is a service lookup. {FAILURE}"),
        Some(name) => format!(
            "`{name}()` looks up the token it is given in a container (it calls `{api}` in {file}), so this call is a service lookup. {WRAPPER_FORM} {FAILURE}"
        ),
    }
}

fn found_in<'v>(types: &mut Types, state: &mut Locator, nodes: &[(Node<'v>, u32)]) -> Vec<(Node<'v>, String)> {
    let packages = container_packages(types, state);
    if packages.is_empty() {
        return Vec::new();
    }
    let mut sites = Vec::new();
    for (node, kind) in nodes {
        let Some(site) = types
            .handle_at(Some(*kind), node.start(), node.end())
            .and_then(|handle| At::of(types, &handle))
        else {
            types.refuse("the compiler has no node for a place the service lookup check reads");
            return Vec::new();
        };
        sites.push((*node, site));
    }
    let names: Vec<String> = sites.iter().flat_map(|(_, site)| asked_names(site)).collect();
    let ahead = types.session.symbols_ahead(&names);
    types.answered(ahead);
    let file = types.file().to_string();
    let own = modules_of(types, &file);
    let mut found = Vec::new();
    for (node, site) in sites {
        if types.refused.is_some() {
            break;
        }
        if let Some(lookup) = (Summaries {
            types: &mut *types,
            state: &mut *state,
        })
        .lookup_at(&site)
        {
            found.push((node, message(&lookup, &own, &packages)));
        }
    }
    found
}

pub fn check(context: &mut Context) {
    let (Some((view, _)), Some(types)) = (context.estree, context.types) else {
        return;
    };
    if context.setting(&format!("{RULE}.root-file")) == Some("true") {
        return;
    }
    let nodes: Vec<(Node, u32)> = view
        .nodes()
        .filter_map(|node| Some((node, compiler_kind(node)?)))
        .collect();
    let mut types = types.borrow_mut();
    if nodes.is_empty() || types.refused.is_some() {
        return;
    }
    let mut state: Locator = types.take_store();
    let found = found_in(&mut types, &mut state, &nodes);
    if types.refused.is_some() {
        return;
    }
    types.put_store(state);
    drop(types);
    let entry_points = context
        .setting(&format!("{RULE}.entry-points"))
        .unwrap_or("[]")
        .to_string();
    for (node, text) in found {
        let conditions = vec![("not-entry-point".to_string(), entry_points.clone())];
        context.report_when(RULE, node.start(), Some(node.end()), text, conditions);
    }
}
