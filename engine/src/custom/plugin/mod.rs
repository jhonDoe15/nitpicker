//! Rules whose logic is a WebAssembly plugin: a core module built against `engine/wit/rule.wit` (interface 1.x),
//! compiled once per run and instantiated per thread. The plugin walks the file through host functions on node
//! handles and returns reports; it has no other imports, so it cannot see files, the network, the clock or the
//! environment. An instance may serve many files; one that stops is dropped.
pub mod abi;
pub mod host;
pub mod java;
pub mod run;
pub mod typescript;

use abi::Host;
use host::{Lines, Offered, Tree};
use wasmi::{Engine, Linker, Memory, Module, Store, TypedFunc};

pub const VERSION: (u32, u32) = (1, 0);
const RULE: &str = "nitpicker:rule/rule@";
/// The most reports one call may return, and the most capture text they may carry.
const MOST_REPORTS: u32 = 10_000;
const MOST_CAPTURE_BYTES: usize = 1 << 20;

pub struct Plugin {
    engine: Engine,
    module: Module,
    linker: Linker<Host>,
    check: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Report {
    pub node: u32,
    pub captures: Vec<(String, String)>,
}

/// The version written after the `@` of an interface name such as `nitpicker:rule/tree@1.0.0`, and its major and
/// minor numbers: three numbers without signs or leading zeros.
fn version(name: &str) -> Option<(&str, u32, u32)> {
    let (_, written) = name.rsplit_once('@')?;
    let parts: Vec<&str> = written.split('.').collect();
    let canonical = |part: &&str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()) && (*part == "0" || !part.starts_with('0'));
    if parts.len() != 3 || !parts.iter().all(canonical) {
        return None;
    }
    Some((written, parts[0].parse().ok()?, parts[1].parse().ok()?))
}

fn other_major(major: u32, minor: u32) -> String {
    format!("it is built for interface {major}.{minor}, and this engine has interface {}.{}", VERSION.0, VERSION.1)
}

/// The name of the plugin's `check` export, or why the module cannot run as a plugin of this engine: an import
/// outside the interface, another major version of it, or a missing export.
fn checked(module: &Module) -> Result<String, String> {
    for import in module.imports() {
        let space = import.module();
        if !space.starts_with("nitpicker:rule/") {
            return Err(format!("it imports `{}` from `{space}`, and a plugin may only import the nitpicker:rule interface", import.name()));
        }
        match version(space) {
            Some((_, major, minor)) if major != VERSION.0 => return Err(other_major(major, minor)),
            Some(_) => {}
            None => return Err(format!("`{space}` names no interface version this engine reads")),
        }
    }
    let check = module.exports().map(|export| export.name().to_string()).find(|name| name.starts_with(RULE) && name.ends_with("#check"));
    if let Some((_, major, minor)) = check.as_deref().and_then(|name| version(name.trim_end_matches("#check"))) {
        if major != VERSION.0 {
            return Err(other_major(major, minor));
        }
    }
    let exported = |name: &str| module.exports().any(|export| export.name() == name);
    let mut missing: Vec<String> = ["memory", "cabi_realloc"].into_iter().filter(|name| !exported(name)).map(str::to_string).collect();
    if check.is_none() {
        missing.insert(0, format!("{RULE}{}.{}.0#check", VERSION.0, VERSION.1));
    }
    match check {
        Some(check) if missing.is_empty() => Ok(check),
        _ => Err(format!("it does not export {}", missing.join(", "))),
    }
}

/// Why the plugin cannot be linked, by the import the engine lacks or gives another signature.
fn linking(error: wasmi::Error) -> String {
    use wasmi::errors::{ErrorKind, InstantiationError, LinkerError};
    let interface = format!("interface {}.{}", VERSION.0, VERSION.1);
    match error.kind() {
        ErrorKind::Linker(LinkerError::MissingDefinition { name, .. }) => {
            format!("it needs `{}` of `{}`, which {interface} of this engine does not have", name.name(), name.module())
        }
        ErrorKind::Linker(LinkerError::InvalidTypeDefinition { name, .. })
        | ErrorKind::Instantiation(InstantiationError::FuncTypeMismatch { name, .. } | InstantiationError::ImportTypeMismatch { name, .. }) => {
            format!("it imports `{}` of `{}` with another signature than {interface} gives it", name.name(), name.module())
        }
        _ => error.to_string(),
    }
}

impl Plugin {
    /// Reads, compiles and checks a plugin.
    pub fn load(bytes: &[u8]) -> Result<Plugin, String> {
        let engine = Engine::default();
        let module = Module::new(&engine, bytes).map_err(|error| format!("not a WebAssembly module: {error}"))?;
        let check = checked(&module)?;
        let mut versions: Vec<String> = module.imports().filter_map(|import| version(import.module()).map(|(written, ..)| written.to_string())).collect();
        versions.push(format!("{}.{}.0", VERSION.0, VERSION.1));
        versions.sort();
        versions.dedup();
        let linker = abi::linker(&engine, &versions).map_err(|error| error.to_string())?;
        Ok(Plugin { engine, module, linker, check })
    }

    /// A fresh instance for one thread.
    pub fn instance(&self) -> Result<Instance, String> {
        let mut store = Store::new(&self.engine, Host::default());
        let instance = self.linker.instantiate_and_start(&mut store, &self.module).map_err(linking)?;
        let check = instance.get_typed_func::<i32, i32>(&store, &self.check).map_err(|error| error.to_string())?;
        let post = instance.get_typed_func::<i32, ()>(&store, &format!("cabi_post_{}", self.check)).ok();
        let memory = instance.get_memory(&store, "memory").ok_or("the plugin exports no memory")?;
        let realloc = instance.get_typed_func::<(i32, i32, i32, i32), i32>(&store, "cabi_realloc").map_err(|error| error.to_string())?;
        (store.data_mut().memory, store.data_mut().realloc) = (Some(memory), Some(realloc));
        Ok(Instance { store, check, post, memory })
    }
}

pub struct Instance {
    store: Store<Host>,
    check: TypedFunc<i32, i32>,
    post: Option<TypedFunc<i32, ()>>,
    memory: Memory,
}

/// Clears the file the host functions read when a check ends, however it ends.
struct Cleared<'s>(&'s mut Store<Host>);

impl Drop for Cleared<'_> {
    fn drop(&mut self) {
        self.0.data_mut().offered = None;
    }
}

fn word(bytes: &[u8], at: usize) -> u32 {
    bytes.get(at..at + 4).map_or(0, |word| u32::from_le_bytes([word[0], word[1], word[2], word[3]]))
}

impl Instance {
    pub fn host_calls(&self) -> u64 {
        self.store.data().host_calls
    }

    /// The reports of the plugin on one node of a file, or why the plugin stopped. After an error the instance is
    /// not to be used again.
    pub fn check(&mut self, tree: &dyn Tree, lines: &Lines, captures: &[(String, Vec<u32>)], node: u32) -> Result<Vec<Report>, String> {
        let offered = Offered { tree, lines, captures };
        // SAFETY: the store keeps this only until `Cleared` drops at the end of this call, while `tree`, `lines`
        // and `captures` are still borrowed, and nothing the plugin can do reaches it after that.
        let offered = unsafe { std::mem::transmute::<Offered<'_>, Offered<'static>>(offered) };
        self.store.data_mut().offered = Some(offered);
        let store = Cleared(&mut self.store);
        let at = self.check.call(&mut *store.0, node as i32).map_err(|error| error.to_string())?;
        let reports = read_result(self.memory.data(&*store.0), at as u32)?;
        if let Some(bad) = reports.iter().find(|report| tree.kind(report.node).is_none()) {
            return Err(format!("a report on no node {} in this file", bad.node));
        }
        if let Some(post) = &self.post {
            post.call(&mut *store.0, at).map_err(|error| error.to_string())?;
        }
        Ok(reports)
    }
}

/// The `result<list<report>, string>` the plugin wrote at `at`, read without copying more than the limits allow.
fn read_result(bytes: &[u8], at: u32) -> Result<Vec<Report>, String> {
    let slice = |at: u32, len: u32| -> Result<&[u8], String> {
        let (at, len) = (at as usize, len as usize);
        bytes.get(at..at.checked_add(len).ok_or("a result outside the plugin's memory")?).ok_or_else(|| "a result outside the plugin's memory".to_string())
    };
    let text = |at: u32, len: u32| -> Result<&str, String> { std::str::from_utf8(slice(at, len)?).map_err(|_| "a string that is not UTF-8".to_string()) };
    let head = slice(at, 12)?;
    let (list, count) = (word(head, 4), word(head, 8));
    if head[0] == 1 {
        return Err(format!("the plugin gave up: {}", String::from_utf8_lossy(slice(list, count.min(MOST_CAPTURE_BYTES as u32))?)));
    }
    if count > MOST_REPORTS {
        return Err(format!("{count} reports from one call, more than {MOST_REPORTS}"));
    }
    let (mut reports, mut copied) = (Vec::with_capacity(count as usize), 0usize);
    for record in slice(list, count * 12)?.chunks(12) {
        let pairs = word(record, 8);
        let pairs = slice(word(record, 4), pairs.checked_mul(16).ok_or("too many captures")?)?;
        let mut captures = Vec::new();
        for pair in pairs.chunks(16) {
            copied += word(pair, 4) as usize + word(pair, 12) as usize;
            if copied > MOST_CAPTURE_BYTES {
                return Err(format!("more than {MOST_CAPTURE_BYTES} bytes of captures from one call"));
            }
            captures.push((text(word(pair, 0), word(pair, 4))?.to_string(), text(word(pair, 8), word(pair, 12))?.to_string()));
        }
        reports.push(Report { node: word(record, 0), captures });
    }
    Ok(reports)
}
