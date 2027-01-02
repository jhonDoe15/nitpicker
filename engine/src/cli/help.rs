//! `--help` and `--version`: what each subcommand takes and the exit statuses, in one place.

use std::fmt::Write as _;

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
  --format json|sarif         the findings report (default) or SARIF 2.1.0"),
    public("typescript-lint", "TypeScript and JavaScript rules on listed files", "\
nitpicker-engine typescript-lint --files <list> [flags]
  --files <list>              one line per file: path, tab, reported path, tab, key=value settings
  --settings <list>           settings that files share, one per line; `#<n>` in the list of files is line n, from 0
  --rules <name,...>          rules to run (`list-rules --language typescript`), custom/<id>
                              the setting `rules=<name,...>` of a file names those of them that are on there
  --custom-rules <path>       custom rule file or folder (repeatable)
  --compiler <tsc> --project <tsconfig.json>   run the rules that need types
  --server <address>          run them on the run's shared compiler server when one listens there
  --typed-sessions <n>        without that server, share the files out between up to n compilers (default 1)
  --type-check <job> --type-check-out <file>   answer a type check job on those compilers too
  --rest-on-stdin             last argument: open the project now, and read the other arguments from stdin, one per line
  --testing-library-utils-module <suffix>  --testing-library-scope  --end-to-end-root <folder>
  --testing-library-upstream
  --format json|sarif         the findings report (default) or SARIF 2.1.0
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
    public("rust-structure", "the structure facts of each Rust fn", "\
nitpicker-engine rust-structure <folder>... | --files <list> [--test-files] [--out <file>]
  --test-files    only {testFiles}: the files that another of the files declares as a test module
  {summary, functions: [{source, function, start, end, lines, parameters, statements, maxControlNesting,
  cyclomatic, cognitive, test}], unparsed: [{file, reason}]}"),
    public("oxlint", "oxlint's own command line, without JavaScript plugins", "\
nitpicker-engine oxlint [oxlint flags] <file or folder>...
  takes the flags of oxlint itself; `nitpicker-engine oxlint --help` lists them"),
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
    public("typescript-import-scan", "module names and re-exports per listed file, as the sibling scan reads them", "\
nitpicker-engine typescript-import-scan --files <list> [--out <file>]"),
    internal("typescript-import-graph", "the import graph of a project and the places that break its rules", "\
nitpicker-engine typescript-import-graph < <request>
Reads a request from the first line of stdin and writes the report as the last line of stdout. A line with questions
before it wants a line with as many answers on stdin."),
    internal("typescript-lint-policy", "the entries of nitpicker's own lint policy for a project, as ESLint reads them", "\
nitpicker-engine typescript-lint-policy < <request>
Reads the project's folder as a JSON text from the first line of stdin and what the policy asks from the rest."),
    internal("typescript-lint-plan", "the files of a lint, grouped by the rules an ESLint config turns on for them", "\
nitpicker-engine typescript-lint-plan < <request>
Reads what is linted from the first line of stdin and the config from the rest; without a config it lists the files."),
    internal("typescript-runner", "a TypeScript runner of nitpicker: its whole report on a project", "\
nitpicker-engine typescript-runner --request <file> --out <file>
  {runner, analyzer, projectRoot, liveProjectRoot, policy: <file>, files: <file>, facts: {...}}: `policy` is the
  project's resolved policy, `files` lists the files of the project and of each source and test root, `null` for a
  root that does not exist, and `facts` holds what only Node can work out"),
    public("typescript-typed", "checks that need the TypeScript 7 compiler's types", "\
nitpicker-engine typescript-typed --compiler <tsc> --project <tsconfig.json> --checks <name,...>
  --all-reads  --input <check>=<file>  --out <file>  --server <address>"),
    public("cpd", "PMD CPD's Java duplicates, as CPD's XML report", "\
nitpicker-engine cpd <folder>... --report <file> [--tokens <n>]"),
    public("java-structure", "Java structure facts", "\
nitpicker-engine java-structure --structure <out> --classes <out> --project <folder> <folder>..."),
    public("java-reuse", "near-duplicate units, definitions and imports per listed Java file, as JSON lines", "\
nitpicker-engine java-reuse --files <list> [--out <file>]"),
    public("java-review", "the source rules of Java and Kotlin that need no build, as JSON lines", "\
nitpicker-engine java-review --in <file> [--out <file>]
  {checks: [<rule>, ...]} on the first line of the input, then one line per file: {path, display, part}"),
    public("java-suppressions", "the annotations that silence PMD, SpotBugs or Error Prone, as JSON lines", "\
nitpicker-engine java-suppressions --in <file> [--out <file>]
  {suppressible: [<check>, ...], accepted: [<marker>, ...]} on the first line of the input, then one line per file: {path, display}"),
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
    internal("java-reuse-ahead", "the Java reuse step, started while the build runs", "\
nitpicker-engine java-reuse-ahead <folder> [--check <request> --out <file>]"),
    internal("call-sites", "what every caller does around each call, and which library members are called", "\
nitpicker-engine call-sites --out <file> --project <folder> --files <list> [--language typescript|java|rust]
  [--tests <list>] [--entries <list>] [--rules-only]
  typescript: [--packages <file>] [--callers <list>]
  java: [--published <list>] [--other <list>] [--library <prefixes>] [--classpath <entries>] [--module-path <entries>]
        [--release <n>] [--source <n>] [--lombok]
  rust: [--published <list>] [--other <list>]"),
    internal("context", "the code model: packages, types and members, with surface and body sizes, and module depth", "\
nitpicker-engine context --language java|rust|typescript --out <file> --project <folder> --files <list> [--packages \
<file>]"),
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
    internal("no-imported-state-change", "objects of another module that a module changes", "\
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
    internal("ignored-falsy-value", "a given 0, false or empty text treated as not given", "\
nitpicker-engine ignored-falsy-value --out <file> --project <folder> --files <list>"),
    internal("unrounded-cents", "prices turned into cents without rounding", "\
nitpicker-engine unrounded-cents --out <file> --project <folder> --files <list>"),
    internal("project-checks", "several commands in one run, which reads each file once for all of them", "\
nitpicker-engine project-checks --steps <file> --out <file>"),
    internal("payment-amount-from-request", "payments whose amount the caller of a route sets", "\
nitpicker-engine payment-amount-from-request --out <file> --project <folder> --files <list>"),
    internal("request-without-route", "requests to an own route that does not exist or refuses the method", "\
nitpicker-engine request-without-route --out <file> --project <folder> --files <list>"),
    internal("skipped-month", "months added to a day that the next month does not have", "\
nitpicker-engine skipped-month --out <file> --project <folder> --files <list>"),
    internal("skipped-request-validation", "validation rules on request classes that never run", "\
nitpicker-engine skipped-request-validation --out <file> --project <folder> --files <list>"),
    internal("work-outlives-timeout", "work that goes on after its timeout and does harm", "\
nitpicker-engine work-outlives-timeout --out <file> --project <folder> --files <list>"),
    internal("stated-values", "formats, value lists, second libraries and defaults across files", "\
nitpicker-engine stated-values --out <file> --project <folder> --files <list> [--rules \
repeated-format,restated-list,second-library,restated-schema,repeated-hook-logic,repeated-block,\
conflicting-default,unread-setting,library-copy]"),
    internal("java-jar-annotations", "the annotation facts of class path jars", "\
nitpicker-engine java-jar-annotations --jars <list> --out <file>"),
    internal("java-back-references", "which lazy to-one relations only mirror a collection that is never \
read unfiltered", "\
nitpicker-engine java-back-references --request <list> --out <file>"),
    internal("java-declarations", "the top-level types of Java files", "\
nitpicker-engine java-declarations --files <list> --out <file>"),
    internal("java-doc-comments", "the documentation comments of Java files", "\
nitpicker-engine java-doc-comments --files <list> --out <file>"),
    internal("java-class-usage", "which declared dependencies the classes of each report use", "\
nitpicker-engine java-class-usage --reports <list> --out <file>"),
    internal("check-keys", "one key per check, over its values and the content of its paths", "\
nitpicker-engine check-keys --request <file> --out <file>"),
    internal("java-repeats", "business conditions and type conversions written again", "\
nitpicker-engine java-repeats --out <file> --project <folder> --files <list> [--lombok] [--classpath <path>] \
[--release <n>]"),
    internal("report-write", "an analyzer's report, cut to the output limit, on stdout", "\
nitpicker-engine report-write --in <plan>"),
    internal("java-format", "the files that google-java-format or palantir-java-format would write in another way", "\
nitpicker-engine java-format --files <list> --out <file> --left <file> [--aosp | --palantir] \
[--formatter-version <version>] [--formatter-jdk <n>] [--skip-javadoc-formatting] \
[--skip-reflowing-long-strings] [--replace]
  --formatter-version is the release to format like, for palantir-java-format, 2.90.0 without it;
  --out gets the files as its --dry-run prints them, --left the ones it has to judge itself;
  --replace writes the formatted files, like its flag of that name"),
    internal("java-design-facts", "the modules, types and callables of the Java design rules' facts", "\
nitpicker-engine java-design-facts --out <file> --project <folder> --files <list>"),
    internal("typescript-functions", "the functions that may be copies or repeat a branch, as JSON lines", "\
nitpicker-engine typescript-functions --project <folder> --in <file> --out <file> [--excepted <file>]"),
    internal("typescript-renamed", "copies of files with their names and values blanked, for the copy detector", "\
nitpicker-engine typescript-renamed --files <list> --tree <folder> [--drop-rows] [--out <file>]"),
    internal("settled-files", "the files that Prettier does not have to judge", "\
nitpicker-engine settled-files --files <list> --options <json> [--out <file>]"),
    internal("token-copies", "copied code, as jscpd finds it", "\
nitpicker-engine token-copies --in <settings, one scan per line> [--out <file>]"),
    internal("typescript-convention-evidence", "what source files say about a project's conventions", "\
nitpicker-engine typescript-convention-evidence --requests <file> [--out <file>]"),
    internal("typescript-knip-report", "knip's report of a workspace, one per knip config", "\
nitpicker-engine typescript-knip-report --dir <workspace> --config <file>... [--loaded <file>] [--values <file>]"),
    internal("typescript-module-links", "what each module imports, re-exports and reads, for the test-only export scan", "\
nitpicker-engine typescript-module-links --request <file> --out <file>"),
    internal("typescript-loaded-folders", "the files that production code loads by a path it makes", "\
nitpicker-engine typescript-loaded-folders --out <file> --project <folder> --files <list>"),
    internal("typescript-loaded-packages", "the packages that code loads by a name it makes", "\
nitpicker-engine typescript-loaded-packages --out <file> --project <folder> --files <list>"),
    internal("typescript-typed-serve", "answer typescript-typed calls on one compiler server, one JSON line each", "\
nitpicker-engine typescript-typed-serve < calls"),
    internal("git-changes", "what a comparison reads from git", "\
nitpicker-engine git-changes --request <file> [--out <file>]"),
    internal("git-checkout", "the worktrees a run checks a commit out into", "\
nitpicker-engine git-checkout --request <file> [--out <file>]"),
    internal("files-with-words", "which files of a project hold one of several words", "\
nitpicker-engine files-with-words --request <file> [--out <file>]"),
    internal("near-duplicate-search", "nitpicker's near-duplicate search", "\
nitpicker-engine near-duplicate-search --in <file> --out <file>"),
    internal("near-duplicate-report", "the findings of the near-duplicate rule", "\
nitpicker-engine near-duplicate-report --in <file> --out <file>"),
    internal("java-reuse-rules", "copied definitions, colliding names, near duplicates, conditions and branches in Java and Kotlin", "\
nitpicker-engine java-reuse-rules --in <file> --out <file>"),
    internal("condition-rules", "decided and overlong conditions, misread numbers, branches that do the same", "\
nitpicker-engine condition-rules --in <file> --out <file>"),
    internal("logic-decide", "answer shared/logic questions with the engine solver, one JSON line each", "\
nitpicker-engine logic-decide --in <jsonl> --out <jsonl>"),
    internal("bytecode-dump", "class files as ASM's tree API shows them", "\
nitpicker-engine bytecode-dump <class, jar or folder>... [--digest] [--stats] [--skip-frames] [--interpreter \
source|basic|none] [--only <text>]"),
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
        let _ = writeln!(text, "  {flag:width$}  {help}");
    }
    text.push_str("\nDebug switches: --debug <name>[=<value>],...\n");
    for switch in DEBUG {
        let _ = writeln!(text, "  {}{}", switch.name, switch.help);
    }
    text
}

/// The text of `nitpicker-engine --help`.
pub fn overview() -> String {
    let width = COMMANDS.iter().map(|command| command.name.len()).max().unwrap_or(0);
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
