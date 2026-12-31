//! The folders that generator configurations write into, as `adapters/generated/generator-configs.mts` finds them.
use crate::project::patterns::js_regex;
use crate::typescript::lint_facts::lexical;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const SKIPPED: [&str; 4] = [".git", "build", "target", "node_modules"];
const BUILD_FILES: [&str; 3] = ["pom.xml", "build.gradle", "build.gradle.kts"];

struct Patterns {
    name: Regex,
    comment: Regex,
    plugin: Regex,
    mybatis: Regex,
    configuration: Regex,
    generator: Regex,
    package: Regex,
    project: Regex,
    basedir: Regex,
}

static PATTERNS: LazyLock<Patterns> = LazyLock::new(|| {
    let pattern = |source: &str| js_regex(source, false);
    Patterns {
        name: pattern(r"^generatorConfig[^/]*\.xml$"),
        comment: pattern(r"<!--[\s\S]*?-->"),
        plugin: pattern(r"<plugin\b[^>]*>([\s\S]*?)</plugin>"),
        mybatis: pattern(r"\bmybatis-generator-maven-plugin\b"),
        configuration: pattern(r"<configurationFile>([^<]*)</configurationFile>"),
        generator: pattern(r"<java(?:Model|Client)Generator\b([^>]*)>"),
        package: pattern(r#"\btargetPackage\s*=\s*(?:"([^"]*)"|'([^']*)')"#),
        project: pattern(r#"\btargetProject\s*=\s*(?:"([^"]*)"|'([^']*)')"#),
        basedir: pattern(r"^\$\{(?:project\.)?basedir\}(?:[\\/]+|$)"),
    }
});

struct Source {
    file: PathBuf,
    module: PathBuf,
}

fn xml(file: &Path) -> Result<Option<String>, String> {
    if !file.is_file() {
        return Ok(None);
    }
    let bytes = std::fs::read(file).map_err(|problem| format!("cannot read {}: {problem}", file.display()))?;
    let text = String::from_utf8_lossy(&bytes);
    Ok(Some(PATTERNS.comment.replace_all(&text, "").into_owned()))
}

fn cleaned(raw: &str) -> Option<String> {
    let trimmed = crate::project::js_trim(raw);
    if trimmed.is_empty() {
        return None;
    }
    let below = PATTERNS.basedir.replace(trimmed, "");
    if below.contains("${") {
        return None;
    }
    let slashed = below.replace('\\', "/");
    let normalized = slashed.strip_prefix("./").unwrap_or(&slashed);
    Some(if normalized.is_empty() { "." } else { normalized }.to_string())
}

fn package_path(raw: &str) -> Option<String> {
    let trimmed = crate::project::js_trim(raw);
    if trimmed.is_empty() || trimmed.contains("${") || trimmed.contains(['/', '\\']) {
        return None;
    }
    let segments: Vec<&str> = trimmed.split('.').collect();
    let plain = |segment: &&str| !matches!(*segment, "" | "." | "..");
    segments.iter().all(plain).then(|| segments.join("/"))
}

fn attribute<'t>(attributes: &'t str, pattern: &Regex) -> Option<&'t str> {
    let found = pattern.captures(attributes)?;
    found.get(1).or_else(|| found.get(2)).map(|value| value.as_str())
}

fn below(root: &Path, folder: &Path) -> String {
    let relative = folder.strip_prefix(root).unwrap_or(folder);
    relative.to_string_lossy().replace('\\', "/")
}

fn module_of(start: &Path, root: &Path) -> PathBuf {
    let marked = |folder: &&Path| BUILD_FILES.iter().any(|name| folder.join(name).exists());
    let mut within = start.ancestors().take_while(|folder| folder.starts_with(root));
    within.find(marked).unwrap_or(start).to_path_buf()
}

fn pom_sources(pom: &Path, root: &Path) -> Result<Vec<Source>, String> {
    let Some(text) = xml(pom)?.filter(|text| PATTERNS.mybatis.is_match(text)) else {
        return Ok(Vec::new());
    };
    let folder = pom.parent().unwrap_or(root);
    let blocks = PATTERNS.plugin.captures_iter(&text).filter_map(|block| block.get(1));
    let configured = blocks
        .filter(|block| PATTERNS.mybatis.is_match(block.as_str()))
        .flat_map(|block| PATTERNS.configuration.captures_iter(block.as_str()));
    Ok(configured
        .filter_map(|found| cleaned(found.get(1).map_or("", |path| path.as_str())))
        .filter(|path| path != ".")
        .map(|path| lexical(&folder.join(path)))
        .filter(|file| file.starts_with(root) && file != root)
        .map(|file| Source {
            file,
            module: folder.to_path_buf(),
        })
        .collect())
}

fn sources(root: &Path) -> Result<Vec<Source>, String> {
    let mut found = Vec::new();
    let mut pending = if root.is_dir() {
        vec![root.to_path_buf()]
    } else {
        Vec::new()
    };
    while let Some(folder) = pending.pop() {
        let problem = |error: std::io::Error| format!("cannot list {}: {error}", folder.display());
        for entry in std::fs::read_dir(&folder).map_err(problem)? {
            let entry = entry.map_err(problem)?;
            let kind = entry.file_type().map_err(problem)?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if kind.is_dir() && !SKIPPED.contains(&name.as_str()) {
                pending.push(entry.path());
            } else if kind.is_file() && PATTERNS.name.is_match(&name) {
                found.push(Source {
                    file: entry.path(),
                    module: module_of(&folder, root),
                });
            } else if kind.is_file() && name == "pom.xml" {
                found.extend(pom_sources(&entry.path(), root)?);
            }
        }
    }
    Ok(found)
}

/// The prefixes of one generator: the package folders that exist, else the project folders that exist, else the one
/// the configuration most likely means.
fn prefixes(root: &Path, source: &Source, project: &str, package: &str) -> Vec<String> {
    let bases = [source.module.as_path(), root];
    let candidates: Vec<(&Path, PathBuf, PathBuf)> = bases
        .iter()
        .enumerate()
        .filter(|(at, base)| *at == 0 || **base != bases[0])
        .filter_map(|(_, base)| {
            let folder = lexical(&base.join(project));
            let full = lexical(&folder.join(package));
            folder.starts_with(root).then_some((*base, folder, full))
        })
        .collect();
    let prefix = |full: &Path| format!("{}/", below(root, full));
    let with_package: Vec<String> = (candidates.iter())
        .filter(|(_, _, full)| full.is_dir())
        .map(|(_, _, full)| prefix(full))
        .collect();
    if !with_package.is_empty() {
        return with_package;
    }
    let with_project: Vec<String> = (candidates.iter())
        .filter(|(_, folder, _)| folder.is_dir())
        .map(|(_, _, full)| prefix(full))
        .collect();
    if !with_project.is_empty() {
        return with_project;
    }
    let module = below(root, &source.module);
    let from_root = !module.is_empty() && (project == module || project.starts_with(&format!("{module}/")));
    let preferred = if from_root { root } else { source.module.as_path() };
    let chosen = candidates.iter().find(|(base, _, _)| *base == preferred);
    chosen
        .or_else(|| candidates.first())
        .map(|(_, _, full)| prefix(full))
        .into_iter()
        .collect()
}

pub fn directories(root: &Path) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    for source in sources(root)? {
        let Some(text) = xml(&source.file)? else { continue };
        for generator in PATTERNS.generator.captures_iter(&text) {
            let attributes = generator.get(1).map_or("", |all| all.as_str());
            let project = attribute(attributes, &PATTERNS.project).and_then(cleaned);
            let package = attribute(attributes, &PATTERNS.package).and_then(package_path);
            if let (Some(project), Some(package)) = (project, package) {
                found.extend(prefixes(root, &source, &project, &package));
            }
        }
    }
    found.sort_unstable();
    found.dedup();
    Ok(found)
}
