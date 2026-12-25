//! `--help` and `--version`: what each subcommand takes and the exit statuses, in one place.

pub struct Command {
    pub name: &'static str,
    pub summary: &'static str,
    /// The usage line and the flags, one per line.
    pub usage: &'static str,
    /// A step of nitpicker's own runs, kept out of the short list.
    pub internal: bool,
}

const fn public(name: &'static str, summary: &'static str, usage: &'static str) -> Command {
    Command {
        name,
        summary,
        usage,
        internal: false,
    }
}

const fn internal(name: &'static str, summary: &'static str, usage: &'static str) -> Command {
    Command {
        name,
        summary,
        usage,
        internal: true,
    }
}

pub const COMMANDS: &[Command] = &[
    public("java", "Java rules on source folders or a file list (the default command)", "\
nitpicker-engine [java] <folder or file>... [flags]
  --files <list>              read the files listed one per line instead of walking folders
  --rules <name,...>          rules to run: rule or check names, groups (`list-rules`), custom/<id>
  --custom-rules <path>       custom rule file or folder (repeatable)
  --custom-rules-root <folder>  match the rules' `files` globs on paths relative to it (default: the working folder)
  --classpath <file or list>  jars and class folders, one per line, or `:`-separated (`;` on Windows)
  --module-path <file or list>
  --spotbugs-classpath <file or list>
  --classes <file or list>    the build's class folders for the sources
  --release <n>  --source <n>  --encoding <charset>
  --lombok  --android-compatible  --test-only
  --duplicates <tokens>       report token duplicates of at least that size
  --audit-calls <file or list>
  --dump                      print the syntax tree of the first file
  --out <file>                write the report there instead of stdout
  --format json|sarif|legacy  the findings report (default), SARIF 2.1.0, or the output before schemaVersion 1"),
    public("typescript-lint", "TypeScript and JavaScript rules on listed files", "\
nitpicker-engine typescript-lint --files <list> [flags]
  --files <list>              one line per file: path, tab, reported path, tab, key=value settings
  --rules <name,...>          rules to run (`list-rules --language typescript`), custom/<id>
  --custom-rules <path>       custom rule file or folder (repeatable)
  --compiler <tsc> --project <tsconfig.json>   run the rules that need types
  --server <address>          run them on the run's shared compiler server when one listens there
  --typed-sessions <n>        without that server, share the files out between up to n compilers (default 1)
  --testing-library-utils-module <suffix>  --testing-library-scope  --end-to-end-root <folder>
  --testing-library-upstream
  --format json|sarif|legacy  the findings report (default), SARIF 2.1.0, or the rows before schemaVersion 1
  --out <file>"),
    public("rust", "built-in and custom rules and token duplicates on Rust source folders or a file list", "\
nitpicker-engine rust <folder or file>... [flags]
  --files <list>              one line per file: path, then a tab and the reported path if it differs
  --custom-rules <path>       custom rule file or folder (repeatable)
  --rules <id,custom/id,...>  the rules to run (default: every built-in rule and every rust rule of the files)
  --duplicates <tokens>       report token duplicates of at least that size
  --depth                     add the code model's depth row of each module
  --imports                   add one row per import from a listed file to a listed file
  --out <file>
  --format json|sarif         the findings report (default) or SARIF 2.1.0
  folders named `target`, `node_modules` and hidden folders are not walked"),
    public("structure", "the structure facts of one language's files", "\
nitpicker-engine structure --language java|rust|typescript <the flags of that language's structure command>
  the same run as java-structure, rust-structure or typescript-structure"),
    public("reuse", "the reuse facts (near-duplicate units, and definitions and imports where the language has them) of one language's files", "\
nitpicker-engine reuse --language java|rust|typescript <the flags of that language's reuse command>
  the same run as java-reuse, rust-reuse or typescript-reuse"),
    public("rust-structure", "the structure facts of each Rust fn", "\
nitpicker-engine rust-structure <folder>... | --files <list> [--test-files] [--out <file>]
  --test-files    only {testFiles}: the files that another of the files declares as a test module
  {summary, functions: [{source, function, start, end, lines, parameters, statements, maxControlNesting,
  cyclomatic, cognitive, test}], unparsed: [{file, reason}]}"),
    public("rust-reuse", "near-duplicate units of each Rust file, as JSON lines", "\
nitpicker-engine rust-reuse <folder>... | --files <list> [--out <file>]"),
    public("list-rules", "the rules --rules can name: id, language, group, what they need, description", "\
nitpicker-engine list-rules [--language java|typescript|rust] [--json] [--custom-rules <path>]...
  --xpath-rules <file>        also list the rules of an XPath rule file
  text: one tab-separated line per rule; --json: [{id, language, group, needs, description?}]"),
    public("check-rules", "check custom rule files", "\
nitpicker-engine check-rules [--json] <rule file or folder>..."),
    public("test-rules", "run the examples of custom rule files", "\
nitpicker-engine test-rules [--compiler <tsc>] <rule file or folder>..."),
    public("tree", "print the tree custom rules match against", "\
nitpicker-engine tree [--language typescript|javascript|java|rust] [--plugin-view] <file>
  --plugin-view: the tree as a WebAssembly rule plugin reads it, with node handles"),
    public("typescript-structure", "function and class metrics of listed TypeScript files", "\
nitpicker-engine typescript-structure --files <list> [--out <file>]"),
    public("typescript-reuse", "definitions, imports and exports per listed file, as JSON lines", "\
nitpicker-engine typescript-reuse --files <list> [--out <file>]"),
    public("typescript-imports", "the modules each listed file names and the files they resolve to", "\
nitpicker-engine typescript-imports --files <list> [--out <file>]"),
    public("typescript-import-extract", "dependency-cruiser's extraction of the listed files", "\
nitpicker-engine typescript-import-extract --files <list> [--out <file>] [--extensions <a,b>] [--paths <file>]"),
    public("typescript-import-scan", "module names and re-exports per listed file, as the sibling scan reads them", "\
nitpicker-engine typescript-import-scan --files <list> [--out <file>]"),
    public("typescript-sibling-files", "the files of other workspace packages a package's program takes in", "\
nitpicker-engine typescript-sibling-files --request <file> [--out <file>]"),
    public("typescript-typed", "checks that need the TypeScript 7 compiler's types", "\
nitpicker-engine typescript-typed --compiler <tsc> --project <tsconfig.json> --checks <name,...>
  --all-reads  --input <check>=<file>  --out <file>  --server <address>"),
    public("cpd", "PMD CPD's Java duplicates, as CPD's XML report", "\
nitpicker-engine cpd <folder>... --report <file> [--tokens <n>]"),
    public("java-structure", "Java structure facts", "\
nitpicker-engine java-structure --structure <out> --classes <out> --project <folder> <folder>..."),
    public("java-reuse", "near-duplicate units, definitions and imports per listed Java file, as JSON lines", "\
nitpicker-engine java-reuse --files <list> [--out <file>]"),
    public("java-module", "every rule family of one Java source set in one process", "\
nitpicker-engine [settings] java-module [--session <inbox>] <request.json>
  {handBack: <file>, families: [{name, command: java|cpd|java-structure|java-reuse|java-design-facts|spring-arch,
  arguments: [...]}]}: each family writes what its own command writes; the hand-back file lists the families that
  stopped, with the exit status of their own command. --debug module-view=separate runs them one by one.
  --session hands the request to the session serving <inbox>, and serves it here when there is none"),
    public("session", "one process serving the Java source sets and effects of a whole build inside a memory budget", "\
nitpicker-engine [settings] session --inbox <folder> [--memory-budget-mb <n>] [--idle-seconds <n>]
  serves the requests callers drop into <folder>: java-module requests (java-module --session <folder> drops them)
  and effects-module requests (one module of an effects request each, in dependency order), until a file named
  finish appears there and every request is answered, or nothing arrives for --idle-seconds (600).
  --memory-budget-mb defaults to half the machine's memory; --debug build-stats=<file> counts each unit"),
    public("effects", "what Java methods do, from class files", "\
nitpicker-engine effects <request.json> | effects --input <input.txt> --output <effects.json> [--dump <file>]"),
    public("spring-arch", "Spring architecture rules on class files", "\
nitpicker-engine spring-arch <output.json> <main class folders> <unit test class folders> [<other test class folders>]
  --classpath <file or list>  --roles <file>"),
    public("forbidden-apis", "forbiddenapis' check of class files against a signatures file", "\
nitpicker-engine forbidden-apis --signatures <file> --out <report> [--classpath <file or list>]... <class folder>...
  the report is the tool's: `ERROR: Forbidden ...` lines, each followed by its `  in <class> (<where>)` line;
  exit status 3 leaves the check to the tool (a signature or class file the engine does not read)"),
    public("java-class-edges", "the class dependency graph of class files, in the lines jdeps prints", "\
nitpicker-engine java-class-edges --out <file> <class folder>...
  one `   <from> -> <to>   classes` line per class reference, as `jdeps -verbose:class -filter:none` prints them;
  exit status 3 leaves the graph to jdeps (a class file the engine cannot read, a folder that does not exist)"),
    internal("run-plugin", "run a WebAssembly rule plugin on files (spike)", "\
nitpicker-engine run-plugin --plugin <file.wasm> --kind <kind,...> [--capture NAME] [--fresh] [--stats] <file>..."),
    internal("java-requests", "several Java calls in one process, each class path entry read once", "\
nitpicker-engine [settings] java-requests --requests <file|-> [--rules <a,b>] [--custom-rules <path>]...
  each line of --requests: the JSON array of one java call's own arguments, --out included, with its own
  request settings and --rules
  stdout: one JSON line per request, {request, out, files, findings, ms, peakMb}"),
    internal("rust-starts", "which calls leave a spawned task or thread running", "\
nitpicker-engine rust-starts --files <list> [--out <file>]"),
    internal("call-sites", "what every caller does around each call, and which library members are called", "\
nitpicker-engine call-sites --out <file> --project <folder> --files <list> [--language typescript|java|rust]
  [--tests <list>] [--entries <list>]
  typescript: [--packages <file>] [--callers <list>]
  java: [--published <list>] [--other <list>] [--library <prefixes>] [--classpath <entries>] [--module-path <entries>]
        [--release <n>] [--source <n>] [--lombok]
  rust: [--published <list>] [--other <list>]"),
    internal("context", "the code model: packages, types and members, with surface and body sizes, and module depth", "\
nitpicker-engine context --language java|rust|typescript --out <file> --project <folder> --files <list> [--packages <file>]"),
    internal("mirrored-expectations", "tests whose expected value repeats the code under test", "\
nitpicker-engine mirrored-expectations --root <folder> --files <list> [--out <file>]"),
    internal("mock-assertions", "tests that assert what a mock returns", "\
nitpicker-engine mock-assertions --root <folder> --files <list> [--out <file>]"),
    internal("migrations", "migrations and stored enums a change breaks, read against the base", "\
nitpicker-engine migrations --root <folder> --files <list> --base <folder> --base-files <list> [--stored-json] [--out <file>]
  --stored-json also reports persisted-json-changed, types stored as JSON that old rows no longer fit
  --files and --base-files name every file of the two trees, one per line, relative to their folder or absolute"),
    internal("helpers", "the helper index: functions with equal bodies and which file may call which", "\
nitpicker-engine helpers --language java|rust|typescript --out <file> --project <folder> --files <list>
  [--modules <file>] [--ask <file>] [--findings] [--rules helper-copy,helper-spelled]"),
    internal("state", "where state is written: per type, its fields, every write and the writes that run together", "\
nitpicker-engine state --language java|rust|typescript --out <file> --project <folder> --files <list> [--findings]
    [--whole-project, java|typescript [--other <list>] [--published <list>] [java settings, as in call-sites]]"),
    internal("list-item-fetch", "list rows that each fetch their own data", "\
nitpicker-engine list-item-fetch --out <file> --project <folder> --files <list>"),
    internal("server-action-without-auth", "server actions that change a record without a sign-in check", "\
nitpicker-engine server-action-without-auth --out <file> --project <folder> --files <list>"),
    internal("new-members", "switches that send a member added by the change to their default", "\
nitpicker-engine new-members --root <folder> --files <list> --base <folder> --base-files <list> [--out <file>]"),
    internal("undefined-client-env", "environment variables that are undefined in browser code", "\
nitpicker-engine undefined-client-env --out <file> --project <folder> --files <list>"),
    internal("stale-prop-copy", "children that keep a prop their parent has replaced", "\
nitpicker-engine stale-prop-copy --out <file> --project <folder> --files <list>"),
    internal("no-imported-state-change", "objects of another module that a module changes (not built yet)", "\
nitpicker-engine no-imported-state-change --out <file> --project <folder> --files <list>"),
    internal("lossy-json-type", "types with a Date, Map or Set on a value read from JSON", "\
nitpicker-engine lossy-json-type --out <file> --project <folder> --files <list>"),
    internal("unchanged-search-in-loop", "searches of a graph or tree that a loop repeats although nothing changes", "\
nitpicker-engine unchanged-search-in-loop --out <file> --project <folder> --files <list>"),
    internal("failed-read-as-empty", "reads whose failure looks like nothing found, and a change relies on it", "\
nitpicker-engine failed-read-as-empty --out <file> --project <folder> --files <list> [--accept log,report]"),
    internal("rescanned-stream-text", "messages of a stream that are searched or copied again for every chunk", "\
nitpicker-engine rescanned-stream-text --out <file> --project <folder> --files <list>"),
    internal("overwritten-merge", "merged values that the options spread after them replace", "\
nitpicker-engine overwritten-merge --out <file> --project <folder> --files <list>"),
    internal("overwritten-optional-spread", "optional filters of which only the last one counts", "\
nitpicker-engine overwritten-optional-spread --out <file> --project <folder> --files <list>"),
    internal("ignored-falsy-value", "a given 0, false or empty text treated as not given (not built yet)", "\
nitpicker-engine ignored-falsy-value --out <file> --project <folder> --files <list>"),
    internal("unrounded-cents", "prices turned into cents without rounding (not built yet)", "\
nitpicker-engine unrounded-cents --out <file> --project <folder> --files <list>"),
    internal("payment-amount-from-request", "payments whose amount the caller of a route sets", "\
nitpicker-engine payment-amount-from-request --out <file> --project <folder> --files <list>"),
    internal("skipped-request-validation", "validation rules on request classes that never run", "\
nitpicker-engine skipped-request-validation --out <file> --project <folder> --files <list>"),
    internal("work-outlives-timeout", "work that goes on after its timeout and does harm", "\
nitpicker-engine work-outlives-timeout --out <file> --project <folder> --files <list>"),
    internal("stated-values", "formats, value lists, second libraries and defaults across files", "\
nitpicker-engine stated-values --out <file> --project <folder> --files <list> [--rules repeated-format,restated-list,second-library,restated-schema,repeated-hook-logic,repeated-block,conflicting-default,unread-setting,library-copy]"),
    internal("java-jar-annotations", "the annotation facts of class path jars", "\
nitpicker-engine java-jar-annotations --jars <list> --out <file>"),
    internal("java-repeats", "business conditions and type conversions written again", "\
nitpicker-engine java-repeats --out <file> --project <folder> --files <list> [--lombok] [--classpath <path>] [--release <n>]"),
    internal("java-design-facts", "the modules and types of the Java design rules' facts", "\
nitpicker-engine java-design-facts --out <file> --project <folder> --files <list>"),
    internal("typescript-estree", "the ESTree JSON of one file", "nitpicker-engine typescript-estree <file>"),
    internal("typescript-gather-sources", "walk folders for nitpicker's TypeScript file list", "\
nitpicker-engine typescript-gather-sources --request <file> --out <file>"),
    internal("typescript-knip-plugins", "knip's plugin inputs of a workspace", "\
nitpicker-engine typescript-knip-plugins --dir <workspace> [--config <file>] [--production]"),
    internal("typescript-knip-installed", "knip's host dependencies, installed binaries and bundled types of a workspace", "\
nitpicker-engine typescript-knip-installed --dir <workspace> [--production]"),
    internal("typescript-knip-unused-files", "knip's unused files of a workspace", "\
nitpicker-engine typescript-knip-unused-files --dir <workspace> [--config <file>] [--production]"),
    internal("typescript-knip-unused-exports", "knip's unused exports, types, enum and namespace members and duplicates of a workspace", "\
nitpicker-engine typescript-knip-unused-exports --dir <workspace> [--config <file>] [--imports]"),
    internal("typescript-knip-dependencies", "knip's dependency, binary and unresolved import issues of a workspace", "\
nitpicker-engine typescript-knip-dependencies --dir <workspace> [--config <file>]"),
    internal("typescript-knip-report", "knip's report of a workspace, one per knip config", "\
nitpicker-engine typescript-knip-report --dir <workspace> --config <file>..."),
    internal("typescript-loaded-folders", "the files that production code loads by a path it makes", "\
nitpicker-engine typescript-loaded-folders --out <file> --project <folder> --files <list>"),
    internal("typescript-loaded-packages", "the packages that code loads by a name it makes", "\
nitpicker-engine typescript-loaded-packages --out <file> --project <folder> --files <list>"),
    internal("typescript-knip-script-inputs", "knip's inputs of manifest scripts, one request per stdin line", "\
nitpicker-engine typescript-knip-script-inputs < requests"),
    internal("typescript-knip-load", "knip's load of config files, one path per stdin line", "\
nitpicker-engine typescript-knip-load < paths"),
    internal("typescript-knip-picomatch", "picomatch's regular expression and matches, one request per stdin line", "\
nitpicker-engine typescript-knip-picomatch < requests"),
    internal("typescript-knip-glob", "knip's globs and gitignore answers for one workspace, one request per stdin line", "\
nitpicker-engine typescript-knip-glob < requests"),
    internal("typescript-typed-serve", "answer typescript-typed calls on one compiler server, one JSON line each", "\
nitpicker-engine typescript-typed-serve < calls"),
    internal("typescript-type-replay", "ask the compiler recorded type questions again", "\
nitpicker-engine typescript-type-replay --compiler <tsc> --project <tsconfig.json> --questions <jsonl> --kinds <json> [--out <jsonl>]"),
    internal("near-duplicate-search", "nitpicker's near-duplicate search", "\
nitpicker-engine near-duplicate-search --in <file> --out <file>"),
    internal("logic-decide", "answer shared/logic questions with the engine solver, one JSON line each", "\
nitpicker-engine logic-decide --in <jsonl> --out <jsonl>"),
    internal("checkstyle-javadoc-trees", "Checkstyle's Javadoc trees of listed files", "\
nitpicker-engine checkstyle-javadoc-trees --files <list> --out <file>"),
    internal("bytecode-dump", "class files as ASM's tree API shows them", "\
nitpicker-engine bytecode-dump <class, jar or folder>... [--digest] [--stats] [--skip-frames] [--interpreter source|basic|none] [--only <text>]"),
];

const EXIT_STATUSES: &str = "\
Exit status:
  0    done (findings do not change the status)
  1    test-rules: an example failed; tree: the file does not parse
  2    usage or input error: unknown flag or rule, missing value, unreadable or unwritable file, bad rule file
  3    the work is handed back to the tool the engine replaces, or the compiler's types are not available
  101  never: a crash is a bug";

pub fn version() -> String {
    format!("nitpicker-engine {}", env!("CARGO_PKG_VERSION"))
}

pub fn command(name: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|command| command.name == name)
}

/// The run settings and debug switches every command takes.
fn settings() -> String {
    use crate::engine::settings::{DEBUG, SETTINGS};
    let flags: Vec<(String, &str)> = SETTINGS
        .iter()
        .map(|setting| {
            (
                format!("{} {}", setting.flag, setting.value.unwrap_or(""))
                    .trim_end()
                    .to_string(),
                setting.help,
            )
        })
        .collect();
    let width = flags.iter().map(|(flag, _)| flag.len()).max().unwrap_or(0);
    let mut text = String::from(
        "Run settings (any command; also keys of a --run file):\n  --run <file.json>  flags as a JSON object: {\"rules\": \"A,B\", \"lombok\": true, \"custom-rules\": [\"x\", \"y\"]}\n",
    );
    for (flag, help) in &flags {
        text.push_str(&format!("  {flag:width$}  {help}\n"));
    }
    text.push_str("\nDebug switches: --debug <name>[=<value>],...\n");
    for switch in DEBUG {
        text.push_str(&format!("  {}{}\n", switch.name, switch.help));
    }
    text
}

/// The text of `nitpicker-engine --help`.
pub fn overview() -> String {
    let width = COMMANDS
        .iter()
        .map(|command| command.name.len())
        .max()
        .unwrap_or(0);
    let listed = |internal: bool| -> String {
        COMMANDS
            .iter()
            .filter(|command| command.internal == internal)
            .map(|command| format!("  {:width$}  {}\n", command.name, command.summary))
            .collect()
    };
    format!(
        "{}\n\nUsage: nitpicker-engine <command> [flags]   (`nitpicker-engine <command> --help` for its flags)\n\nCommands:\n{}\nSteps of nitpicker's own runs:\n{}\n{}\n{}\n",
        version(),
        listed(false),
        listed(true),
        settings(),
        EXIT_STATUSES
    )
}

/// The text of `nitpicker-engine <command> --help`.
pub fn of(command: &Command) -> String {
    format!(
        "{}: {}\n\nUsage: {}\n\nRun settings, --run <file.json> and --debug: `nitpicker-engine --help`.\n\n{}\n",
        command.name, command.summary, command.usage, EXIT_STATUSES
    )
}
