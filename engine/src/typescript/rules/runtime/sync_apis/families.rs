//! `sync-node-apis.mts`: the modules whose synchronous functions block the event loop, and what to use instead.
use crate::typescript::rules::module_values::Bindings;

pub const FS_MODULES: &[&str] = &["fs", "node:fs", "graceful-fs"];
pub const FS_EXTRA_MODULES: &[&str] = &["fs-extra"];
pub const CHILD_PROCESS_MODULES: &[&str] = &["child_process", "node:child_process"];
pub const CRYPTO_MODULES: &[&str] = &["crypto", "node:crypto"];
pub const ZLIB_MODULES: &[&str] = &["zlib", "node:zlib"];
pub const EXECA_MODULES: &[&str] = &["execa"];
pub const WORKER_MODULES: &[&str] = &["worker_threads", "node:worker_threads"];
pub const FRAMEWORK_MODULES: &[&str] = &[
    "express",
    "fastify",
    "koa",
    "@koa/router",
    "koa-router",
    "hono",
    "@hapi/hapi",
    "restify",
    "connect",
    "polka",
    "h3",
    "itty-router",
];
pub const NEST_MODULES: &[&str] = &["@nestjs/common"];
pub const ROUTE_METHODS: &[&str] = &[
    "get", "post", "put", "patch", "delete", "all", "head", "options", "use", "route",
];
pub const NEST_DECORATORS: &[&str] = &["Get", "Post", "Put", "Patch", "Delete", "All", "Head", "Options"];
pub const SYNCHRONOUS_CALLBACK_METHODS: &[&str] = &[
    "map",
    "forEach",
    "filter",
    "reduce",
    "reduceRight",
    "some",
    "every",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "flatMap",
    "sort",
    "toSorted",
];

const FS_PROMISES: &str = "\"node:fs/promises\"";
const DESCRIPTOR_CALLS: &[&str] = &[
    "closeSync",
    "readSync",
    "writeSync",
    "readvSync",
    "writevSync",
    "fstatSync",
    "fsyncSync",
    "fdatasyncSync",
    "ftruncateSync",
    "futimesSync",
    "fchmodSync",
    "fchownSync",
];
const CRYPTO_SYNC_CALLS: &[&str] = &[
    "pbkdf2Sync",
    "scryptSync",
    "hkdfSync",
    "generateKeySync",
    "generateKeyPairSync",
    "generatePrimeSync",
    "checkPrimeSync",
];
const SUBPROCESS_SYNC_CALLS: &[&str] = &["execSync", "execFileSync", "spawnSync"];
const BCRYPT_SYNC_CALLS: &[&str] = &["hashSync", "compareSync", "genSaltSync"];
const EXECA_SYNC_CALLS: &[&str] = &["execaSync", "execaCommandSync"];
const SUBPROCESS_CAVEAT: &str = "The result becomes `{ stdout, stderr }` strings instead of a Buffer and a failure rejects with a different error shape, so check what the code does with both";

/// One group of modules and the synchronous functions of them that are reported.
pub struct Family {
    pub modules: &'static [&'static str],
    matches: fn(&str) -> bool,
    alternative: fn(&str) -> String,
}

impl Family {
    pub fn matches(&self, name: &str) -> bool {
        (self.matches)(name)
    }

    pub fn alternative(&self, name: &str) -> String {
        (self.alternative)(name)
    }
}

/// A family with the names the file binds to its modules.
pub struct FamilyBindings {
    pub family: &'static Family,
    pub bindings: Bindings,
}

fn ends_with_sync(name: &str) -> bool {
    name.ends_with("Sync")
}

fn async_name(name: &str) -> &str {
    name.strip_suffix("Sync").unwrap_or(name)
}

fn promisified(name: &str) -> String {
    format!(
        "`await promisify({})(...)` with `promisify` from \"node:util\"",
        async_name(name)
    )
}

fn fs_alternative(name: &str) -> String {
    let handle =
        format!("a `FileHandle` from `open()` of {FS_PROMISES} (`await handle.read()`, `await handle.close()`)");
    match name {
        "globSync" => format!("`for await (const entry of glob(pattern))` with `glob` from {FS_PROMISES}"),
        "existsSync" => {
            format!("`access` or `stat` from {FS_PROMISES} (`await access(path)` rejects when the path is missing)")
        }
        _ if DESCRIPTOR_CALLS.contains(&name) => handle,
        _ => format!("`await {}()` from {FS_PROMISES}", async_name(name)),
    }
}

fn fs_extra_alternative(name: &str) -> String {
    format!(
        "`await {}()` from \"fs-extra\"",
        if name == "existsSync" {
            "pathExists"
        } else {
            async_name(name)
        }
    )
}

fn subprocess_alternative(name: &str) -> String {
    let imports = "from \"node:child_process\" and `promisify` from \"node:util\"";
    if name == "execSync" {
        return format!(
            "`await promisify(exec)(command)` with `exec` {imports}, which keeps the shell that `execSync` runs the command in (`execFile` runs none, so `&&`, pipes and globs would fail). {SUBPROCESS_CAVEAT}"
        );
    }
    format!(
        "`await promisify(execFile)(file, args)` with `execFile` {imports}, which runs the file without a shell. {SUBPROCESS_CAVEAT}"
    )
}

pub static FAMILIES: [Family; 8] = [
    Family {
        modules: FS_MODULES,
        matches: ends_with_sync,
        alternative: fs_alternative,
    },
    Family {
        modules: FS_EXTRA_MODULES,
        matches: ends_with_sync,
        alternative: fs_extra_alternative,
    },
    Family {
        modules: CHILD_PROCESS_MODULES,
        matches: |name| SUBPROCESS_SYNC_CALLS.contains(&name),
        alternative: subprocess_alternative,
    },
    Family {
        modules: CRYPTO_MODULES,
        matches: |name| CRYPTO_SYNC_CALLS.contains(&name),
        alternative: promisified,
    },
    Family {
        modules: ZLIB_MODULES,
        matches: ends_with_sync,
        alternative: |name| format!("{}, or the stream `pipeline` API", promisified(name)),
    },
    Family {
        modules: &["bcrypt"],
        matches: |name| BCRYPT_SYNC_CALLS.contains(&name),
        alternative: |name| format!("`await {}()` from \"bcrypt\"", async_name(name)),
    },
    Family {
        modules: &["bcryptjs"],
        matches: |name| BCRYPT_SYNC_CALLS.contains(&name),
        alternative: |name| format!("`await {}()` from \"bcryptjs\"", async_name(name)),
    },
    Family {
        modules: EXECA_MODULES,
        matches: |name| EXECA_SYNC_CALLS.contains(&name),
        alternative: |name| format!("`await {}()`", async_name(name)),
    },
];
