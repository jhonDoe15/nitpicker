use super::super::Listing;
use super::resolve;
use crate::helpers::{Reexport, Source};
use crate::typescript::ParsedFile;
use crate::typescript::imports::listed;
use crate::typescript::structure::reuse::FileFacts;
use std::collections::HashSet;

const EXTENSIONS: &[&str] = &["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];
const ERASED: &[&str] = &[
    "import-type-only",
    "export-type-only",
    "type-import",
    "tsd-file",
    "tsd-type",
    "tsd-amd",
];

fn relative(specifier: &str) -> bool {
    specifier == "." || specifier == ".." || specifier.starts_with("./") || specifier.starts_with("../")
}

fn target(listing: &Listing, from: &str, specifier: &str) -> String {
    let resolved = relative(specifier)
        .then(|| resolve::resolve(listing, from, specifier))
        .flatten();
    resolved.unwrap_or_else(|| specifier.to_string())
}

fn edges(listing: &Listing, file: &ParsedFile, source: &mut Source) {
    let Ok(dependencies) = listed(file) else {
        source.unresolved = true;
        return;
    };
    for dependency in dependencies {
        let (Some(specifier), Some(kind)) = (dependency[0].as_str(), dependency[1].as_str()) else {
            continue;
        };
        let found = relative(specifier)
            .then(|| resolve::resolve(listing, &source.file, specifier))
            .flatten();
        if found.is_some() {
            let written = specifier.rsplit('/').next().unwrap_or_default();
            let suffix = written.rsplit_once('.').map(|(_, suffix)| suffix);
            let suffix = suffix.filter(|suffix| EXTENSIONS.contains(suffix)).unwrap_or_default();
            source.suffix = Some(suffix.to_string());
        }
        if ERASED.contains(&kind) {
            continue;
        }
        match found {
            Some(found) => {
                source.imports.insert(found);
            }
            None => source.unresolved |= relative(specifier) || !listing.modules.external(&source.file, specifier),
        }
    }
}

pub fn link(listing: &Listing, file: &ParsedFile, source: &mut Source, facts: &FileFacts, erased: &HashSet<String>) {
    let name = source.file.clone();
    edges(listing, file, source);
    for import in &facts.imports {
        let from = target(listing, &name, &import.specifier);
        let entries = import
            .default_name
            .iter()
            .map(|local| (local, "default"))
            .chain(import.namespace_name.iter().map(|local| (local, "*")))
            .chain(import.named.iter().map(|named| (&named.local, named.imported.as_str())));
        for (local, imported) in entries {
            source.origins.insert(local.clone(), format!("{from}#{imported}"));
        }
    }
    for local in facts
        .exports
        .locals
        .iter()
        .filter(|local| !erased.contains(&local.exported))
    {
        let imported = source
            .origins
            .get(&local.local)
            .and_then(|origin| origin.split_once('#'));
        let Some((from, imported)) = imported.filter(|(from, _)| *from != name) else {
            continue;
        };
        let names = Some(vec![(imported.to_string(), local.exported.clone())]);
        source.reexports.push(Reexport {
            target: from.to_string(),
            names,
        });
    }
    for reexport in &facts.exports.reexports {
        let found = target(listing, &name, &reexport.specifier);
        let names = (!reexport.star).then(|| {
            let kept = reexport.names.iter().filter(|one| !erased.contains(&one.exported));
            kept.map(|one| (one.imported.clone(), one.exported.clone())).collect()
        });
        source.reexports.push(Reexport { target: found, names });
    }
}
