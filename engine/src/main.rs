mod behaviours;
mod branches;
mod checkouts;
mod cli;
mod conditions;
mod container_images;
mod context;
mod custom;
mod engine;
mod equal_forms;
mod file_words;
mod fitted_report;
mod git_changes;
mod git_commands;
mod helpers;
mod java;
mod listing;
mod members;
mod migrations;
mod mirrored;
mod mocked;
mod near;
mod pass;
mod persisted;
mod project;
mod query_text;
mod repeated;
mod round_trip_names;
mod rust;
mod solver;
mod source_align;
mod source_text;
mod stated;
mod time_zones;
mod token_copies;
mod typescript;
mod wording;

/// `use tree_sitter::Node` in a check means the engine's own node (`engine::tree`), not the library's.
extern crate self as tree_sitter;
pub use engine::tree::{Language, Node, Parser, Tree};

/// The allocators of musl, which the packaged Linux binaries link, and of glibc are slower when threads allocate at
/// once; musl's many times.
#[cfg(all(target_os = "linux", not(test)))]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[cfg(all(target_os = "linux", not(test)))]
unsafe extern "C" {
    fn mi_collect(force: bool);
}

/// Hands the memory the allocator holds free back to the system, where the allocator offers that. A process that
/// answers many calls keeps the high-water mark of its largest call otherwise: freed pages stay with the allocator
/// until later calls reuse them.
pub fn release_freed_memory() {
    #[cfg(all(target_os = "linux", not(test)))]
    unsafe {
        mi_collect(true);
    }
}

const SESSION_KINDS: engine::session::Kinds = &[
    &java::module::unit::UNITS,
    &java::effects::SESSION_UNITS,
    &java::index::SESSION_UNITS,
    &pass::SESSION_UNITS,
];

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|first| first == "oxlint") {
        return cli::linter::run(&args[1..]);
    }
    let (command, rest) = cli::command(args);
    engine::guard::start().unwrap_or_else(|problem| cli::fail(&problem));
    let work = std::thread::Builder::new()
        .stack_size(engine::guard::STACK)
        .spawn(move || run(command, &rest));
    if let Err(payload) = work
        .map_err(|problem| cli::fail(&format!("no work thread: {problem}")))
        .and_then(std::thread::JoinHandle::join)
    {
        std::process::exit(
            payload
                .downcast::<engine::stop::Stop>()
                .map_or(engine::stop::PANICKED, |stopped| stopped.status),
        );
    }
    std::process::ExitCode::SUCCESS
}

fn run(command: &str, rest: &[String]) {
    if let Some(step) = pass::step(command, rest) {
        return pass::over(step);
    }
    match command {
        "project-checks" => pass::run(rest),
        "java" => cli::java::run(rest),
        "rust" => rust::cli::run(rest),
        "rust-structure" => rust::cli::structure(rest),
        "rust-reuse" => rust::cli::reuse(rest),
        "undefined-client-env" => typescript::client_env::run(rest),
        "work-outlives-timeout" => typescript::outlived_timeout::run(rest),
        "request-without-route" => typescript::missing_routes::run(rest),
        "server-action-without-auth" => typescript::server_actions::run(rest),
        "failed-read-as-empty" => typescript::failures::reads::run(rest),
        "skipped-month" => typescript::skipped_month::run(rest),
        "payment-amount-from-request" => typescript::payment_amounts::run(rest),
        "skipped-request-validation" => typescript::request_rules::run(rest),
        "settled-files" => typescript::settled::run(rest),
        "typescript-lint" => cli::typescript::lint(rest),
        "check-rules" => custom::check_rules(rest),
        "test-rules" => custom::examples::test_rules(rest),
        "tree" => custom::printer::print_tree(rest),
        "list-rules" => cli::rules::list(rest),
        "typescript-structure" => cli::typescript::structure(rest),
        "typescript-reuse" => cli::typescript::reuse(rest),
        "typescript-lint-plan" => typescript::lint_config::command::run(rest),
        "typescript-lint-policy" => typescript::lint_config::command::run_policy(rest),
        "typescript-renamed" => typescript::renamed::command::run(rest),
        "token-copies" => token_copies::run(rest),
        "files-with-words" => file_words::run(rest),
        "git-changes" => git_changes::run(rest),
        "git-checkout" => checkouts::run(rest),
        "typescript-convention-evidence" => typescript::rules::convention_evidence::run(rest),
        "typescript-imports" => cli::typescript::imports(rest),
        "typescript-import-graph" => typescript::import_graph::run(rest),
        "typescript-import-scan" => typescript::import_scan::run(rest),
        "typescript-typed" => cli::typescript::typed(rest),
        "typescript-typed-serve" => cli::typescript::typed_serve(rest),
        "cpd" => java::cpd::run(rest),
        "java-structure" => java::structure::run(rest),
        "java-reuse" => cli::java::reuse(rest),
        "java-reuse-ahead" => java::reuse::ahead::run(rest),
        "java-reuse-rules" => java::reuse::whole::run(rest),
        "java-review" => java::review::run(rest),
        "java-suppressions" => java::suppressions::run(rest),
        "java-module" => java::module::run(rest),
        "report-write" => fitted_report::run(rest),
        "session" => engine::session::run(rest, SESSION_KINDS),
        "java-design-facts" => java::design_facts::run(rest),
        "java-repeats" => java::repeats::run(rest),
        "call-sites" => context::calls::command::run(rest),
        "context" => context::command::run(rest),
        "migrations" => migrations::run(rest),
        "new-members" => members::run(rest),
        "mirrored-expectations" => mirrored::run(rest),
        "mock-assertions" => mocked::run(rest),
        "state" => context::state::run(rest),
        "effects" => java::effects::run(rest),
        "spring-arch" => java::spring_arch::run(rest),
        "forbidden-apis" => java::forbidden_apis::run(rest),
        "java-format" => java::formatter::run(rest),
        "java-class-edges" => java::class_graph::run(rest),
        "java-back-references" => java::back_references::run(rest),
        "java-class-usage" => java::class_usage::run(rest),
        "java-declarations" => java::declarations::run(rest),
        "java-doc-comments" => java::doc_comments::run(rest),
        "check-keys" => java::check_keys::run(rest),
        "java-jar-annotations" => java::jar_annotations::run(rest),
        "typescript-knip-report" => typescript::knip::report::run(rest),
        "typescript-loaded-folders" => typescript::knip::loaded_folders::run(rest),
        "typescript-module-links" => typescript::module_links::run(rest),
        "typescript-loaded-packages" => typescript::knip::loaded_folders::packages::run(rest),
        "near-duplicate-search" => near::near_duplicate_search(rest),
        "near-duplicate-report" => near::report::near_duplicate_report(rest),
        "condition-rules" => conditions::run(rest),
        "logic-decide" => solver::cli::run(rest),
        "bytecode-dump" => java::bytecode::dump::run(rest),
        other => unreachable!("{other} is listed in cli::help but not run"),
    }
}
