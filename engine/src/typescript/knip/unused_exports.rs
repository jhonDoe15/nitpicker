//! knip's `exports`, `types`, `enumMembers`, `namespaceMembers` and `duplicates` issues for one workspace, from the
//! engine's import graph: the facts `getImportsAndExports` collects per project file (`collect`), the module graph's
//! `importedBy` maps, and the export loop of `analyze` (`graph/analyze.ts`) over knip's graph explorer (`explore`).
//! Whatever this port does not follow exactly hands the workspace back to knip.
mod collect;
mod explore;
pub(super) mod imports;
mod refs;

#[cfg(test)]
mod flow_tests;
#[cfg(test)]
mod package_tests;
#[cfg(test)]
mod tests;

use super::files::paths;
use super::unused_files::{Analysed, Hand, analysed, hand, ignore_matchers, is_ignored};
pub(super) use collect::{Facts, Reading, comments_import, facts};
use collect::{Kind, Maps, Spot};
use explore::{Graph, has_strictly_enum_references, has_strictly_ns_references, is_member_referenced, is_referenced};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The tags `isAlwaysIgnored` (`util/tag.ts`) skips an export for.
const ALWAYS_IGNORED: [&str; 3] = ["@public", "@beta", "@alias"];

/// The issue types this command answers.
const TYPES: [&str; 5] = ["exports", "types", "enumMembers", "namespaceMembers", "duplicates"];

/// `typescript-knip-unused-exports --dir <workspace> [--config <knip config JSON file>]`: one JSON object,
/// `{"issues": [{"file", "exports", "types", "enumMembers", "namespaceMembers", "duplicates"}],
/// "handBack": null}` with knip's issues per workspace-relative file, as its JSON reporter writes them, or
/// `{"handBack": [reasons]}` when knip has to answer. The `namespace` that knip puts next to an unused export (one of
/// the namespace imports of its file) is left out: no report shows it.
pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new("typescript-knip-unused-exports", args);
    let mut dir = None;
    let mut imports = false;
    let mut config = Value::Object(Default::default());
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--dir" => dir = Some(arguments.value("--dir")),
            "--imports" => imports = true,
            "--config" => {
                let file = arguments.value("--config");
                config = serde_json::from_str(&crate::cli::args::read(&file)).unwrap_or_else(|problem| {
                    crate::cli::fail(&format!("typescript-knip-unused-exports: {file} is not JSON: {problem}"))
                });
            }
            other => arguments.unknown(other),
        }
    }
    let dir = arguments.required(dir, "--dir");
    let answer = if imports { packages(Path::new(&dir), &config) } else { unused_exports(Path::new(&dir), &config) };
    println!("{answer}");
}

/// knip's export issues for the workspace `dir` (knip's only workspace) with the knip `config`, or the reasons it
/// cannot say.
pub fn unused_exports(dir: &Path, config: &Value) -> Value {
    match find(dir, config) {
        Ok(issues) => json!({ "issues": issues, "handBack": null }),
        Err(reasons) => json!({ "handBack": reasons }),
    }
}

/// One issue as the JSON reporter writes it.
fn issue(spot: &Spot) -> Value {
    json!({ "name": spot.name, "line": spot.line, "col": spot.col, "pos": spot.pos })
}

fn member_issue(parent: &str, spot: &Spot) -> Value {
    json!({ "namespace": parent, "name": spot.name, "line": spot.line, "col": spot.col, "pos": spot.pos })
}

/// The modules named by every project file the entries reach, for the dependency checks.
pub(super) fn module_names(dir: &Path, config: &Value) -> Result<(Analysed, BTreeMap<PathBuf, imports::Names>), Hand> {
    let mut analysed = analysed(dir, config, false)?;
    let facts = std::mem::take(&mut analysed.facts);
    Ok((analysed, facts.into_iter().map(|(path, found)| (path, found.names)).collect()))
}

/// `typescript-knip-unused-exports --imports`: knip's `imports.external` and `imports.unresolved` of every project
/// file, in knip's order.
pub fn packages(dir: &Path, config: &Value) -> Value {
    match analysed(dir, config, false) {
        Ok(analysed) => {
            let files: Vec<Value> = analysed.facts.iter().map(|(path, found)| {
                json!({ "file": path.to_string_lossy(), "imports": imports::to_json(&found.packages), "unclassified": found.unclassified })
            }).collect();
            json!({ "files": files, "cwd": analysed.cwd, "handBack": null })
        }
        Err(reasons) => json!({ "handBack": reasons }),
    }
}

/// The issues per file. `IssueCollector` keeps one issue per member name, so a member declared twice counts once.
fn find(dir: &Path, config: &Value) -> Result<Vec<Value>, Hand> {
    for key in ["ignoreExportsUsedInFile", "include", "exclude", "tags", "ignoreMembers"] {
        if config.get(key).is_some() {
            return hand(format!("config {key}"));
        }
    }
    let include_entry = config.get("includeEntryExports").and_then(Value::as_bool).unwrap_or(false);
    let analysed = analysed(dir, config, false)?;
    if !analysed.unsettled.is_empty() {
        return Err(analysed.unsettled);
    }
    let facts = &analysed.facts;
    let mut imported_by: HashMap<PathBuf, Maps> = HashMap::new();
    for found in facts.values() {
        for (target, maps) in &found.internal {
            imported_by.entry(target.clone()).or_default().merge(maps);
        }
    }
    let exports: HashMap<PathBuf, BTreeSet<String>> =
        facts.iter().map(|(path, found)| (path.clone(), names(found))).collect();
    let entries: HashSet<PathBuf> = analysed.entries.iter().map(PathBuf::from).collect();
    let graph = Graph { imported_by: &imported_by, exports: &exports, entries: &entries };
    let hidden = ignore_matchers(&analysed.cwd, config, &["ignore"])?;
    let off: Vec<&str> = TYPES.into_iter().filter(|kind| config["rules"][*kind] == "off").collect();
    let mut issues = Vec::new();
    for (path, found) in facts {
        let file = path.to_string_lossy();
        if is_ignored(&hidden, &file)? {
            continue;
        }
        let mut by_type: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
        if include_entry || !entries.contains(path) {
            let unused = unused_in(&graph, facts, path, found, include_entry)?;
            for item in unused.exports {
                let kind = if item.kind.is_type() { "types" } else { "exports" };
                by_type.entry(kind).or_default().push(issue(&item.spot));
            }
            let mut listed = HashSet::new();
            for (parent, member) in unused.members {
                if !listed.insert((&parent.spot.name, &member.spot.name)) {
                    continue;
                }
                let kind = if parent.kind == Kind::Enum { "enumMembers" } else { "namespaceMembers" };
                by_type.entry(kind).or_default().push(member_issue(&parent.spot.name, &member.spot));
            }
        }
        let duplicates = found.duplicates.iter().filter(|spots| spots.len() > 1);
        let duplicates: Vec<Value> = duplicates.map(|spots| Value::Array(spots.iter().map(issue).collect())).collect();
        if !duplicates.is_empty() {
            by_type.insert("duplicates", duplicates);
        }
        by_type.retain(|kind, _| !off.contains(kind));
        if by_type.is_empty() {
            continue;
        }
        let mut entry = json!({ "file": paths::relative(&analysed.cwd, &file) });
        for kind in TYPES {
            entry[kind] = Value::Array(by_type.remove(kind).unwrap_or_default());
        }
        issues.push(entry);
    }
    Ok(issues)
}

/// The names a file exports, for the loader check of `isReferenced`.
fn names(found: &Facts) -> BTreeSet<String> {
    found.exports.iter().map(|item| item.spot.name.clone()).collect()
}

/// What `analyzeGraph` finds unused in one file: its exports and the members of its referenced enums and namespaces.
struct Unused<'f> {
    exports: Vec<&'f collect::Export>,
    members: Vec<(&'f collect::Export, &'f collect::Member)>,
}

/// The `enumMembers` and `namespaceMembers` loop of `analyzeGraph` for a referenced enum or namespace: nothing is
/// reported when it is enumerated (`Object.keys` and the like) or used whole, and a member is unused when the file does
/// not use it and no file reaches it as `Name.Member`.
fn unused_members<'f>(
    graph: &Graph,
    path: &Path,
    item: &'f collect::Export,
    imports: &Maps,
) -> Vec<(&'f collect::Export, &'f collect::Member)> {
    let name = item.spot.name.as_str();
    if imports.enumerated.contains(name) || imports.refs.contains(name) {
        return Vec::new();
    }
    if item.kind == Kind::Enum && has_strictly_enum_references(imports, name) {
        return Vec::new();
    }
    let used = |member: &&collect::Member| {
        always_ignored(&member.tags)
            || member.refs_in_file
            || is_member_referenced(graph, path, &format!("{name}.{}", member.spot.name))
    };
    item.members.iter().filter(|member| !used(member)).map(|member| (item, member)).collect()
}

fn always_ignored(tags: &BTreeSet<String>) -> bool {
    ALWAYS_IGNORED.iter().any(|tag| tags.contains(*tag))
}

/// The export loop of `analyzeGraph` for one file that is no entry (or `includeEntryExports` is on): the exports no
/// other file uses, with knip's default issue types (`nsExports` and `nsTypes` off, `enumMembers` and
/// `namespaceMembers` on).
fn unused_in<'f>(
    graph: &Graph,
    facts: &BTreeMap<PathBuf, Facts>,
    path: &Path,
    found: &'f Facts,
    include_entry: bool,
) -> Result<Unused<'f>, Hand> {
    let mut unused = Unused { exports: Vec::new(), members: Vec::new() };
    let imports = graph.imported_by.get(path);
    for item in &found.exports {
        let name = item.spot.name.as_str();
        if always_ignored(&item.tags) {
            continue;
        }
        if let Some(imports) = imports {
            let (referenced, entry) = is_referenced(graph, path, name, include_entry);
            if let Some(entry) = entry {
                if !include_entry {
                    continue;
                }
                let tagged = facts.get(&entry).and_then(|other| other.export(name)).map(|other| &other.tags);
                if !referenced && tagged.is_some_and(always_ignored) {
                    continue;
                }
            }
            if referenced {
                if !item.members.is_empty() {
                    unused.members.extend(unused_members(graph, path, item, imports));
                }
                continue;
            }
        }
        let (strictly_ns, _) = has_strictly_ns_references(graph, path, name);
        if item.refs_in_file || strictly_ns || used_in_used_export(graph, path, found, item, include_entry, &mut None) {
            continue;
        }
        unused.exports.push(item);
    }
    Ok(unused)
}

/// `isReferencedInUsedExport` without `ignoreExportsUsedInFile`: an export another used export of the file refers
/// to is used; refs from types, interfaces and enums do not count.
fn used_in_used_export(
    graph: &Graph,
    path: &Path,
    found: &Facts,
    item: &collect::Export,
    include_entry: bool,
    visited: &mut Option<HashSet<String>>,
) -> bool {
    for containing in &item.referenced_in {
        let Some(outer) = found.export(containing) else { continue };
        if outer.kind.is_type() {
            continue;
        }
        if outer.refs_in_file || is_referenced(graph, path, containing, include_entry).0 {
            return true;
        }
        if outer.referenced_in.is_empty() {
            continue;
        }
        if visited.get_or_insert_with(HashSet::new).insert(containing.clone())
            && used_in_used_export(graph, path, found, outer, include_entry, visited)
        {
            return true;
        }
    }
    false
}
