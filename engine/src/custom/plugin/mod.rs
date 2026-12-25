//! Rules whose logic is a WebAssembly plugin: a core module built against `engine/wit/rule.wit` (interface 1.x),
//! compiled once per run and instantiated per thread. The plugin walks the file through host functions on node
//! handles and returns reports; it has no other imports, so it cannot see files, the network, the clock or the
//! environment. An instance may serve many files; one that stops is dropped.
pub mod abi;
pub mod host;
pub mod java;
pub mod rules;
pub mod typescript;

use abi::Host;
use host::{Lines, Offered, Tree};
use wasmi::{Config, EnforcedLimits, Engine, Linker, Memory, Module, Store, StoreLimitsBuilder, TrapCode, TypedFunc};

pub const VERSION: (u32, u32) = (1, 1);
const RULE: &str = "nitpicker:rule/rule@";
/// The most reports one call may return, and the most capture text they may carry, each capture counting 16 bytes
/// more for its two lengths and places.
const MOST_REPORTS: u32 = 10_000;
const MOST_CAPTURE_BYTES: usize = 1 << 20;
/// The most linear memory one instance may grow to, and the most table entries it may hold.
const MOST_MEMORY: usize = 64 << 20;
const MOST_TABLE_ENTRIES: usize = 100_000;
/// The fuel one call may burn, about one unit per WebAssembly instruction; host functions charge for their work.
pub const FUEL_PER_CALL: u64 = 100_000_000;
/// The fuel all calls of one rule on one file may burn together.
pub const FUEL_PER_FILE: u64 = 1_000_000_000;

pub struct Plugin {
    /// How many files the plugin stopped on in this run, of every rule that names it.
    stops: std::sync::atomic::AtomicUsize,
    /// Whether the plugin is started again however often it stopped, as `test-rules` wants for each example.
    patient: std::sync::atomic::AtomicBool,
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
    let canonical = |part: &&str| {
        !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()) && (*part == "0" || !part.starts_with('0'))
    };
    if parts.len() != 3 || !parts.iter().all(canonical) {
        return None;
    }
    Some((written, parts[0].parse().ok()?, parts[1].parse().ok()?))
}

fn other_major(major: u32, minor: u32) -> String {
    format!(
        "it is built for interface {major}.{minor}, and this engine has interface {}.{}",
        VERSION.0, VERSION.1
    )
}

/// The name of the plugin's `check` export, or why the module cannot run as a plugin of this engine: an import
/// outside the interface, another major version of it, or a missing export.
fn checked(module: &Module) -> Result<String, String> {
    for import in module.imports() {
        let space = import.module();
        if !space.starts_with("nitpicker:rule/") {
            return Err(format!(
                "it imports `{}` from `{space}`, and a plugin may only import the nitpicker:rule interface",
                import.name()
            ));
        }
        match version(space) {
            Some((_, major, minor)) if major != VERSION.0 => return Err(other_major(major, minor)),
            Some(_) => {}
            None => return Err(format!("`{space}` names no interface version this engine reads")),
        }
    }
    let check = module
        .exports()
        .map(|export| export.name().to_string())
        .find(|name| name.starts_with(RULE) && name.ends_with("#check"));
    if let Some((_, major, minor)) = check
        .as_deref()
        .and_then(|name| version(name.trim_end_matches("#check")))
    {
        if major != VERSION.0 {
            return Err(other_major(major, minor));
        }
    }
    let exported = |name: &str| module.exports().any(|export| export.name() == name);
    let mut missing: Vec<String> = ["memory", "cabi_realloc"]
        .into_iter()
        .filter(|name| !exported(name))
        .map(str::to_string)
        .collect();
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
            format!(
                "it needs `{}` of `{}`, which {interface} of this engine does not have",
                name.name(),
                name.module()
            )
        }
        ErrorKind::Linker(LinkerError::InvalidTypeDefinition { name, .. })
        | ErrorKind::Instantiation(
            InstantiationError::FuncTypeMismatch { name, .. } | InstantiationError::ImportTypeMismatch { name, .. },
        ) => {
            format!(
                "it imports `{}` of `{}` with another signature than {interface} gives it",
                name.name(),
                name.module()
            )
        }
        _ => error.to_string(),
    }
}

impl std::fmt::Debug for Plugin {
    fn fmt(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(out, "Plugin({})", self.check)
    }
}

/// Whether a call stopped because it used up its fuel.
fn out_of_fuel(error: &wasmi::Error) -> bool {
    error.as_trap_code() == Some(TrapCode::OutOfFuel)
}

impl Plugin {
    /// Reads, compiles and checks a plugin.
    pub fn load(bytes: &[u8]) -> Result<Plugin, String> {
        let mut config = Config::default();
        config.consume_fuel(true).enforced_limits(EnforcedLimits::strict());
        let engine = Engine::new(&config);
        let module = Module::new(&engine, bytes).map_err(|error| format!("not a WebAssembly module: {error}"))?;
        let check = checked(&module)?;
        let mut versions: Vec<String> = module
            .imports()
            .filter_map(|import| version(import.module()).map(|(written, ..)| written.to_string()))
            .collect();
        versions.push(format!("{}.{}.0", VERSION.0, VERSION.1));
        versions.sort();
        versions.dedup();
        let linker = abi::linker(&engine, &versions).map_err(|error| error.to_string())?;
        Ok(Plugin {
            stops: Default::default(),
            patient: Default::default(),
            engine,
            module,
            linker,
            check,
        })
    }

    /// The interface version the plugin's `check` export names, such as `1.0.0`.
    pub fn interface(&self) -> &str {
        version(self.check.trim_end_matches("#check")).map_or("", |(written, ..)| written)
    }

    /// Starts the plugin on every file however many it stopped on.
    pub fn keep_starting(&self) {
        self.patient.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    /// Whether the plugin stopped on too many files of this run to be started again.
    pub fn retired(&self, most: usize) -> bool {
        !self.patient.load(std::sync::atomic::Ordering::Relaxed)
            && self.stops.load(std::sync::atomic::Ordering::Relaxed) >= most
    }

    /// A fresh instance for one thread, its memory and tables capped; its start function and then its
    /// `_initialize` export (how reactor modules such as TinyGo's run their initialisers), if any, run on one call's
    /// fuel.
    pub fn instance(&self) -> Result<Instance, String> {
        let limits = StoreLimitsBuilder::new()
            .memory_size(MOST_MEMORY)
            .table_elements(MOST_TABLE_ENTRIES)
            .instances(1)
            .memories(1)
            .tables(1)
            .build();
        let mut store = Store::new(
            &self.engine,
            Host {
                limits,
                ..Host::default()
            },
        );
        store.limiter(|host| &mut host.limits);
        store.set_fuel(FUEL_PER_CALL).map_err(|error| error.to_string())?;
        let instance =
            self.linker
                .instantiate_and_start(&mut store, &self.module)
                .map_err(|error| match out_of_fuel(&error) {
                    true => format!("its start function ran out of fuel ({FUEL_PER_CALL} units)"),
                    false => linking(error),
                })?;
        let check = instance
            .get_typed_func::<i32, i32>(&store, &self.check)
            .map_err(|error| error.to_string())?;
        let post = instance
            .get_typed_func::<i32, ()>(&store, &format!("cabi_post_{}", self.check))
            .ok();
        let memory = instance
            .get_memory(&store, "memory")
            .ok_or("the plugin exports no memory")?;
        let realloc = instance
            .get_typed_func::<(i32, i32, i32, i32), i32>(&store, "cabi_realloc")
            .map_err(|error| error.to_string())?;
        (store.data_mut().memory, store.data_mut().realloc) = (Some(memory), Some(realloc));
        if let Some(initialize) = instance.get_func(&store, "_initialize") {
            let initialize = initialize
                .typed::<(), ()>(&store)
                .map_err(|_| "its `_initialize` export takes or returns values; it must take none".to_string())?;
            initialize
                .call(&mut store, ())
                .map_err(|error| match out_of_fuel(&error) {
                    true => {
                        format!("its `_initialize` ran out of fuel ({FUEL_PER_CALL} units, with the start function)")
                    }
                    false => format!("its `_initialize` stopped: {error}"),
                })?;
        }
        let started = FUEL_PER_CALL - store.get_fuel().unwrap_or(0).min(FUEL_PER_CALL);
        Ok(Instance {
            store,
            check,
            post,
            memory,
            started,
        })
    }
}

pub struct Instance {
    /// The fuel its start function burned.
    pub started: u64,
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
    bytes
        .get(at..at + 4)
        .map_or(0, |word| u32::from_le_bytes([word[0], word[1], word[2], word[3]]))
}

impl Instance {
    /// The reports of the plugin on one node of a file, or why the plugin stopped. The call may burn at most
    /// `FUEL_PER_CALL` of the `fuel` left, which it takes what it burned from. After an error the instance is not
    /// to be used again.
    pub fn check(
        &mut self,
        offered: (&dyn Tree, &Lines, &[(String, Vec<u32>)]),
        node: u32,
        fuel: &mut u64,
    ) -> Result<Vec<Report>, String> {
        let given = (*fuel).min(FUEL_PER_CALL);
        self.store.set_fuel(given).map_err(|error| error.to_string())?;
        let result = self.call(offered, node);
        *fuel -= given - self.store.get_fuel().unwrap_or(0).min(given);
        result.map_err(|(error, fuelled)| match fuelled {
            true if given < FUEL_PER_CALL => "it ran out of fuel for this file".to_string(),
            true => format!("it ran out of fuel on one node ({FUEL_PER_CALL} units)"),
            false => error,
        })
    }

    fn call(
        &mut self,
        (tree, lines, captures): (&dyn Tree, &Lines, &[(String, Vec<u32>)]),
        node: u32,
    ) -> Result<Vec<Report>, (String, bool)> {
        let offered = Offered { tree, lines, captures };
        // SAFETY: the store keeps this only until `Cleared` drops at the end of this call, while `tree`, `lines`
        // and `captures` are still borrowed, and nothing the plugin can do reaches it after that.
        let offered = unsafe { std::mem::transmute::<Offered<'_>, Offered<'static>>(offered) };
        self.store.data_mut().offered = Some(offered);
        let store = Cleared(&mut self.store);
        let failed = |error: wasmi::Error| (error.to_string(), out_of_fuel(&error));
        let plain = |message: String| (message, false);
        let at = self.check.call(&mut *store.0, node as i32).map_err(failed)?;
        let reports = read_result(self.memory.data(&*store.0), at as u32).map_err(plain)?;
        if let Some(bad) = reports.iter().find(|report| tree.kind(report.node).is_none()) {
            return Err(plain(format!("a report on no node {} in this file", bad.node)));
        }
        if let Some(post) = &self.post {
            post.call(&mut *store.0, at).map_err(failed)?;
        }
        Ok(reports)
    }
}

/// The `result<list<report>, string>` the plugin wrote at `at`, read without copying more than the limits allow.
fn read_result(bytes: &[u8], at: u32) -> Result<Vec<Report>, String> {
    let slice = |at: u32, len: u32| -> Result<&[u8], String> {
        let (at, len) = (at as usize, len as usize);
        bytes
            .get(at..at.checked_add(len).ok_or("a result outside the plugin's memory")?)
            .ok_or_else(|| "a result outside the plugin's memory".to_string())
    };
    let text = |at: u32, len: u32| -> Result<&str, String> {
        std::str::from_utf8(slice(at, len)?).map_err(|_| "a string that is not UTF-8".to_string())
    };
    let head = slice(at, 12)?;
    let (list, count) = (word(head, 4), word(head, 8));
    if head[0] == 1 {
        return Err(format!(
            "the plugin gave up: {}",
            String::from_utf8_lossy(slice(list, count.min(MOST_CAPTURE_BYTES as u32))?)
        ));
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
            copied += 16 + word(pair, 4) as usize + word(pair, 12) as usize;
            if copied > MOST_CAPTURE_BYTES {
                return Err(format!(
                    "more than {MOST_CAPTURE_BYTES} bytes of captures from one call"
                ));
            }
            captures.push((
                text(word(pair, 0), word(pair, 4))?.to_string(),
                text(word(pair, 8), word(pair, 12))?.to_string(),
            ));
        }
        reports.push(Report {
            node: word(record, 0),
            captures,
        });
    }
    Ok(reports)
}
