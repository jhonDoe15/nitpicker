mod behaviours;
mod cli;
mod container_images;
mod context;
mod custom;
mod engine;
mod equal_forms;
mod git_commands;
mod helpers;
mod java;
mod members;
mod migrations;
mod mirrored;
mod mocked;
mod persisted;
mod near;
mod repeated;
mod rust;
mod solver;
mod stated;
mod typescript;
mod wording;

/// `use tree_sitter::Node` in a check means the engine's own node (`engine::tree`), not the library's.
extern crate self as tree_sitter;
pub use engine::tree::{Language, Node, Parser, Tree};

/// The allocator of musl, which the packaged Linux binaries link, is many times slower when threads allocate at
/// once; this one is not.
#[cfg(target_env = "musl")]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[cfg(target_env = "musl")]
unsafe extern "C" {
    fn mi_collect(force: bool);
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
unsafe extern "C" {
    fn malloc_trim(pad: usize) -> std::ffi::c_int;
}

/// Hands the memory the allocator holds free back to the system, where the allocator offers that (musl builds with
/// mimalloc, glibc builds). A process that answers many calls keeps the high-water mark of its largest call
/// otherwise: freed pages stay with the allocator until later calls reuse them.
pub fn release_freed_memory() {
    #[cfg(target_env = "musl")]
    unsafe {
        mi_collect(true);
    }
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        malloc_trim(0);
    }
}

const SESSION_KINDS: engine::session::Kinds = &[&java::module::unit::UNITS, &java::effects::SESSION_UNITS, &java::index::SESSION_UNITS];

fn main() {
    let (command, rest) = cli::command(std::env::args().skip(1).collect());
    engine::guard::start().unwrap_or_else(|problem| cli::fail(&problem));
    let work = std::thread::Builder::new().stack_size(engine::guard::STACK).spawn(move || run(command, &rest));
    if let Err(payload) = work.map_err(|problem| cli::fail(&format!("no work thread: {problem}"))).and_then(|work| work.join()) {
        std::process::exit(payload.downcast::<engine::stop::Stop>().map_or(engine::stop::PANICKED, |stopped| stopped.status));
    }
}

fn run(command: &str, rest: &[String]) {
    match command {
        "java" => cli::java::run(rest),
        "rust" => rust::cli::run(rest),
        "structure" => cli::facts::structure(rest),
        "reuse" => cli::facts::reuse(rest),
        "rust-structure" => rust::cli::structure(rest),
        "rust-reuse" => rust::cli::reuse(rest),
        "rust-starts" => rust::starts::command::run(rest),
        "stated-values" => stated::run(rest),
        "list-item-fetch" => typescript::row_fetches::run(rest),
        "undefined-client-env" => typescript::client_env::run(rest),
        "work-outlives-timeout" => typescript::outlived_timeout::run(rest),
        "server-action-without-auth" => typescript::server_actions::run(rest),
        "stale-prop-copy" => typescript::stale_copy::run(rest),
        "no-imported-state-change" => typescript::imported_state::run(rest),
        "lossy-json-type" => typescript::lossy_json::run(rest),
        "unchanged-search-in-loop" => typescript::unchanged_search::run(rest),
        "failed-read-as-empty" => typescript::failures::reads::run(rest),
        "rescanned-stream-text" => typescript::rescanned_stream::run(rest),
        "overwritten-merge" => typescript::overwritten::merges::run(rest),
        "overwritten-optional-spread" => typescript::overwritten::halves::run(rest),
        "ignored-falsy-value" => typescript::ignored_falsy::run(rest),
        "unrounded-cents" => typescript::unrounded_cents::run(rest),
        "payment-amount-from-request" => typescript::payment_amounts::run(rest),
        "skipped-request-validation" => typescript::request_rules::run(rest),
        "typescript-lint" => cli::typescript::lint(rest),
        "check-rules" => custom::check_rules(rest),
        "test-rules" => custom::examples::test_rules(rest),
        "tree" => custom::printer::print_tree(rest),
        "run-plugin" => custom::plugin::run::run_plugin(rest),
        "list-rules" => cli::rules::list(rest),
        "typescript-structure" => cli::typescript::structure(rest),
        "typescript-reuse" => cli::typescript::reuse(rest),
        "typescript-imports" => cli::typescript::imports(rest),
        "typescript-import-extract" => typescript::imports::run(rest),
        "typescript-import-scan" => typescript::import_scan::run(rest),
        "typescript-sibling-files" => typescript::sibling_files::run(rest),
        "typescript-typed" => cli::typescript::typed(rest),
        "typescript-typed-serve" => cli::typescript::typed_serve(rest),
        "cpd" => java::cpd::run(rest),
        "java-structure" => java::structure::run(rest),
        "java-reuse" => cli::java::reuse(rest),
        "java-module" => java::module::run(rest),
        "session" => engine::session::run(rest, SESSION_KINDS),
        "java-requests" => cli::java::requests::run(rest),
        "java-design-facts" => java::design_facts::run(rest),
        "java-repeats" => java::repeats::run(rest),
        "call-sites" => context::calls::command::run(rest),
        "context" => context::command::run(rest),
        "migrations" => migrations::run(rest),
        "new-members" => members::run(rest),
        "mirrored-expectations" => mirrored::run(rest),
        "mock-assertions" => mocked::run(rest),
        "helpers" => helpers::command::run(rest),
        "state" => context::state::run(rest),
        "effects" => java::effects::run(rest),
        "spring-arch" => java::spring_arch::run(rest),
        "forbidden-apis" => java::forbidden_apis::run(rest),
        "java-class-edges" => java::class_graph::run(rest),
        "java-jar-annotations" => java::jar_annotations::run(rest),
        "typescript-estree" => cli::typescript::estree(rest),
        "typescript-gather-sources" => typescript::imports::gather::run(rest),
        "typescript-knip-plugins" => typescript::knip::run(rest),
        "typescript-knip-installed" => typescript::knip::installed::run(rest),
        "typescript-knip-unused-files" => typescript::knip::unused_files::run(rest),
        "typescript-knip-unused-exports" => typescript::knip::unused_exports::run(rest),
        "typescript-knip-dependencies" => typescript::knip::dependencies::run(rest),
        "typescript-knip-report" => typescript::knip::report::run(rest),
        "typescript-loaded-folders" => typescript::knip::loaded_folders::run(rest),
        "typescript-loaded-packages" => typescript::knip::loaded_folders::packages::run(rest),
        "typescript-knip-script-inputs" => typescript::knip::scripts::run_lines(),
        "typescript-knip-load" => typescript::knip::configs::load_lines(),
        "typescript-knip-picomatch" => typescript::knip::picomatch::run_lines(),
        "typescript-knip-glob" => typescript::knip::files::run_lines(),
        "typescript-type-replay" => cli::typescript::type_replay(rest),
        "near-duplicate-search" => near::near_duplicate_search(rest),
        "logic-decide" => solver::cli::run(rest),
        "checkstyle-javadoc-trees" => java::checkstyle::dump(rest),
        "bytecode-dump" => java::bytecode::dump::run(rest),
        other => unreachable!("{other} is listed in cli::help but not run"),
    }
}
