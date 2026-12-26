//! `fs-twins.mts`: the promise version of each synchronous file system call, and which arguments fit it.

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum First {
    Path,
    /// The synchronous call also takes a file descriptor, which the promise version doesn't.
    PathOrDescriptor,
    /// A path, with an option about missing entries the promise version doesn't have.
    PathWithEntryOption,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Twin {
    pub name: &'static str,
    pub max_arguments: usize,
    pub first: First,
}

const fn twin(name: &'static str, max_arguments: usize, first: First) -> Twin {
    Twin {
        name,
        max_arguments,
        first,
    }
}

const FS_TWINS: &[(&str, Twin)] = &[
    ("readFileSync", twin("readFile", 2, First::PathOrDescriptor)),
    ("writeFileSync", twin("writeFile", 3, First::PathOrDescriptor)),
    ("appendFileSync", twin("appendFile", 3, First::PathOrDescriptor)),
    ("readdirSync", twin("readdir", 2, First::Path)),
    ("mkdirSync", twin("mkdir", 2, First::Path)),
    ("rmSync", twin("rm", 2, First::Path)),
    ("renameSync", twin("rename", 2, First::Path)),
    ("copyFileSync", twin("copyFile", 3, First::Path)),
    ("statSync", twin("stat", 2, First::PathWithEntryOption)),
    ("lstatSync", twin("lstat", 2, First::PathWithEntryOption)),
    ("unlinkSync", twin("unlink", 1, First::Path)),
    ("accessSync", twin("access", 2, First::Path)),
    ("chmodSync", twin("chmod", 2, First::Path)),
    ("mkdtempSync", twin("mkdtemp", 2, First::Path)),
    ("realpathSync", twin("realpath", 2, First::Path)),
];
const FS_EXTRA_TWINS: &[(&str, Twin)] = &[
    ("ensureDirSync", twin("ensureDir", 2, First::Path)),
    ("mkdirsSync", twin("mkdirs", 2, First::Path)),
    ("mkdirpSync", twin("mkdirp", 2, First::Path)),
    ("ensureFileSync", twin("ensureFile", 1, First::Path)),
    ("copySync", twin("copy", 3, First::Path)),
    ("moveSync", twin("move", 3, First::Path)),
    ("removeSync", twin("remove", 1, First::Path)),
    ("emptyDirSync", twin("emptyDir", 1, First::Path)),
    ("outputFileSync", twin("outputFile", 3, First::Path)),
    ("readJsonSync", twin("readJson", 2, First::Path)),
    ("writeJsonSync", twin("writeJson", 3, First::Path)),
    ("outputJsonSync", twin("outputJson", 3, First::Path)),
    ("pathExistsSync", twin("pathExists", 1, First::Path)),
    ("existsSync", twin("pathExists", 1, First::Path)),
];
/// What `existsSync` of Node becomes: `access`, which rejects where the path is missing.
pub const ACCESS_TWIN: Twin = twin("access", 1, First::Path);

pub fn is_node_fs(module: &str) -> bool {
    matches!(module, "fs" | "node:fs")
}

pub fn twin_of(module: &str, method: &str) -> Option<Twin> {
    if method == "existsSync" && is_node_fs(module) {
        return Some(ACCESS_TWIN);
    }
    let table = match module {
        "fs-extra" => FS_EXTRA_TWINS,
        _ if is_node_fs(module) => FS_TWINS,
        _ => return None,
    };
    table.iter().find(|(name, _)| *name == method).map(|(_, twin)| *twin)
}
