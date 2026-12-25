mod class_facts;
#[cfg(test)]
mod tests;

use class_facts::Facts;
use rayon::prelude::*;
use serde_json::{Map, Value};
use std::io::Read;
use std::path::Path;

const BOOT_METADATA: &str = "META-INF/spring-configuration-metadata.json";
const LARGEST_CLASS: u64 = 32 * 1024 * 1024;

fn is_scanned(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".class") else {
        return false;
    };
    let declaration = ["module-info", "package-info"]
        .iter()
        .any(|skipped| stem == *skipped || stem.strip_suffix(skipped).is_some_and(|folder| folder.ends_with('/')));
    !declaration && !name.starts_with("META-INF/versions/")
}

fn scan(jar: &Path) -> Option<Value> {
    let file = std::fs::File::open(jar).ok()?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file)).ok()?;
    let reads_keys = archive.index_for_name(BOOT_METADATA).is_none();
    let mut facts = Facts::default();
    let mut bytes = Vec::new();
    for position in 0..archive.len() {
        if !is_scanned(&archive.name_for_index(position)?.ok()?) {
            continue;
        }
        let entry = archive.by_index(position).ok()?;
        if entry.size() > LARGEST_CLASS {
            return None;
        }
        bytes.clear();
        entry.take(LARGEST_CLASS + 1).read_to_end(&mut bytes).ok()?;
        facts.add(&bytes, reads_keys)?;
    }
    Some(facts.json())
}

pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new("java-jar-annotations", args);
    let (mut jars, mut out) = (None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--jars" => jars = Some(arguments.value("--jars")),
            "--out" => out = Some(arguments.value("--out")),
            _ => arguments.unknown(&argument),
        }
    }
    let jars = crate::cli::args::lines(&arguments.required(jars, "--jars"));
    let out = arguments.required(out, "--out");
    let scanned: Map<String, Value> = jars
        .par_iter()
        .filter_map(|jar| Some((jar.clone(), scan(Path::new(jar))?)))
        .collect::<Vec<_>>()
        .into_iter()
        .collect();
    crate::cli::args::write(&out, &Value::Object(scanned).to_string());
}
