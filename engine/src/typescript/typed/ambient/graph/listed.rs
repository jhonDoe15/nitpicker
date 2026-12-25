//! The graph of a parent tsconfig's ambient files, opened once per run.
use super::{Graph, normalized};
use crate::typescript::typed::ambient::{Ambient, slashed};
use crate::typescript::types::server::{Project, Server};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex};

type Shared = Arc<Mutex<Option<Option<Arc<Listed>>>>>;

/// The graphs of this run, by what decides them. A run checks one unchanging tree, so they stay as they are.
static GRAPHS: LazyLock<Mutex<HashMap<String, Shared>>> = LazyLock::new(Mutex::default);

fn has_relative_text(value: &Value) -> bool {
    match value {
        Value::String(text) => text.starts_with('.'),
        Value::Array(items) => items.iter().any(has_relative_text),
        Value::Object(fields) => fields.values().any(has_relative_text),
        _ => false,
    }
}

/// The config that loads the ambient files alone, in the parent tsconfig's folder. The package's own `paths` and the
/// types it includes by itself belong to no other package. None when an option names a path from the package's folder.
pub(in crate::typescript::typed::ambient) fn graph_config(
    config: &Map<String, Value>,
    folder: &Path,
    ambient: &Ambient,
) -> Option<Value> {
    let mut options = config
        .get("compilerOptions")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    options.remove("paths");
    if options.values().any(has_relative_text) {
        return None;
    }
    options.insert("types".to_string(), json!([]));
    let mut written = json!({ "compilerOptions": options, "include": [], "files": ambient.files });
    if let Some(extended) = config.get("extends") {
        let extended = extended
            .as_str()
            .filter(|name| name.starts_with('.') || Path::new(name).is_absolute())?;
        written["extends"] = json!(normalized(&folder.join(extended)));
    }
    Some(written)
}

/// The options the graph has to share with a package's program. The others hold what the config of the graph leaves
/// out, or where a config lies.
pub(in crate::typescript::typed::ambient) fn shared_options(project: &Project) -> Value {
    let mut options = project.options.clone();
    if let Some(options) = options.as_object_mut() {
        for own in ["paths", "pathsBasePath", "types", "configFilePath"] {
            options.remove(own);
        }
    }
    options
}

/// Whether the file is one of the compiler's own libraries, which lie inside the compiler or beside it.
pub(in crate::typescript::typed::ambient) fn is_library(file: &str, compiler: &Path) -> bool {
    file.starts_with("bundled:")
        || Path::new(file)
            .parent()
            .is_some_and(|folder| Some(folder) == compiler.parent())
}

pub(in crate::typescript::typed::ambient) struct Listed {
    pub graph: Graph,
    pub options: Value,
}

fn listed_graph(
    server: &mut Server,
    compiler: &Path,
    written: &Value,
    ambient: &Ambient,
) -> Result<Option<Listed>, String> {
    if std::fs::write(&ambient.graph, written.to_string()).is_err() {
        return Ok(None);
    }
    let project = server.open(&slashed(&ambient.graph))?;
    let mut listed = server.source_file_names(&project)?;
    listed.retain(|file| !is_library(file, compiler));
    let mapped: Vec<String> = project.options["paths"]
        .as_object()
        .map(|paths| paths.keys().cloned().collect())
        .unwrap_or_default();
    Ok(Some(Listed {
        graph: Graph::of(listed, &mapped),
        options: shared_options(&project),
    }))
}

/// The size and time of each ambient file, so that a changed one is read again.
fn stamps(files: &[String]) -> String {
    let stamp = |file: &String| {
        let found = std::fs::metadata(file).ok();
        let changed = found
            .as_ref()
            .and_then(|found| found.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok());
        format!(
            "{}:{}",
            found.map_or(0, |found| found.len()),
            changed.map_or(0, |changed| changed.as_nanos())
        )
    };
    files.iter().map(stamp).collect::<Vec<_>>().join(",")
}

/// The graph for these options and files, loaded by the first call that asks; the others wait for it. When it cannot
/// be loaded, no other call tries again.
pub(in crate::typescript::typed::ambient) fn graph_for(
    server: &mut Server,
    compiler: &Path,
    written: &Value,
    ambient: &Ambient,
) -> Result<Option<Arc<Listed>>, String> {
    let key = format!(
        "{}\n{}\n{}\n{written}",
        compiler.display(),
        ambient.folder.display(),
        stamps(&ambient.files)
    );
    let shared = GRAPHS
        .lock()
        .map_err(|_| "the ambient graphs are lost")?
        .entry(key)
        .or_default()
        .clone();
    let mut known = shared.lock().map_err(|_| "the ambient graph is lost")?;
    if let Some(graph) = known.as_ref() {
        return Ok(graph.clone());
    }
    *known = Some(None);
    let graph = listed_graph(server, compiler, written, ambient)?.map(Arc::new);
    *known = Some(graph.clone());
    Ok(graph)
}
