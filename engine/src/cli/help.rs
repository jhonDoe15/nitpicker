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
    Command { name, summary, usage, internal: false }
}

const fn internal(name: &'static str, summary: &'static str, usage: &'static str) -> Command {
    Command { name, summary, usage, internal: true }
}

pub const COMMANDS: &[Command] = &[
    public("java", "Java rules on source folders or a file list (the default command)", "\
nitpicker-engine [java] <folder or file>... [flags]
  --files <list>              read the files listed one per line instead of walking folders
  --rules <name,...>          rules to run: rule or check names, groups (`list-rules`), custom/<id>
  --custom-rules <path>       custom rule file or folder (repeatable)
  --classpath <file or list>  jars and class folders, one per line or `:`-separated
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
  --out <file>
  --format json|sarif         the findings report (default) or SARIF 2.1.0
  folders named `target`, `node_modules` and hidden folders are not walked"),
    public("rust-structure", "the structure facts of each Rust fn", "\
nitpicker-engine rust-structure <folder>... | --files <list> [--out <file>]
  {summary, functions: [{source, function, start, end, lines, parameters, statements, maxControlNesting,
  cyclomatic, cognitive, test}], unparsed: [{file, reason}]}"),
    public("rust-reuse", "near-duplicate units of each Rust file, as JSON lines", "\
nitpicker-engine rust-reuse <folder>... | --files <list> [--out <file>]"),
    public("python", "custom rules, structure metrics and token duplicates on Python source folders or a file list", "\
nitpicker-engine python <folder or file>... [flags]
  --files <list>              one line per file: path, then a tab and the reported path if it differs
  --custom-rules <path>       custom rule file or folder (repeatable)
  --rules <custom/id,...>     the rules to run (default: every python custom rule of the files)
  --duplicates <tokens>       report token duplicates of at least that size
  --target-version <py3X>     Python syntax version (default: latest)
  --out <file>
  --format json|sarif         the findings report (default) or SARIF 2.1.0"),
    public("python-structure", "function, lambda and class metrics of listed Python files", "\
nitpicker-engine python-structure --project <folder> --files <list> --structure <out> [--classes <out>] [--target-version <py3X>]"),
    public("python-import-scan", "imports or full file facts per listed Python file", "\
nitpicker-engine python-import-scan --request <file> [--out <file>] [--target-version <py3X>]"),
    public("python-reuse", "near-duplicate units of each Python file, as JSON lines", "\
nitpicker-engine python-reuse <folder>... | --files <list> [--out <file>] [--target-version <py3X>]"),
    public("list-rules", "the rules --rules can name: id, language, group, what they need, description", "\
nitpicker-engine list-rules [--language java|typescript|rust|python] [--json] [--custom-rules <path>]...
  --xpath-rules <file>        also list the rules of an XPath rule file
  text: one tab-separated line per rule; --json: [{id, language, group, needs, description?}]"),
    public("check-rules", "check custom rule files", "\
nitpicker-engine check-rules [--json] <rule file or folder>..."),
    public("test-rules", "run the examples of custom rule files", "\
nitpicker-engine test-rules [--compiler <tsc>] <rule file or folder>..."),
    public("tree", "print the tree custom rules match against", "\
nitpicker-engine tree [--language typescript|javascript|java|rust|python] [--plugin-view] <file>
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
    public("effects", "what Java methods do, from class files", "\
nitpicker-engine effects <request.json> | effects --input <input.txt> --output <effects.json> [--dump <file>]"),
    public("spring-arch", "Spring architecture rules on class files", "\
nitpicker-engine spring-arch <output.json> <main class folders> <unit test class folders> [<other test class folders>]
  --classpath <file or list>  --roles <file>"),
    internal("run-plugin", "run a WebAssembly rule plugin on files (spike)", "\
nitpicker-engine run-plugin --plugin <file.wasm> --kind <kind,...> [--capture NAME] [--fresh] [--stats] <file>..."),
    internal("java-design-facts", "the modules and types of the Java design rules' facts", "\
nitpicker-engine java-design-facts --out <file> --project <folder> --files <list>"),
    internal("typescript-estree", "the ESTree JSON of one file", "nitpicker-engine typescript-estree <file>"),
    internal("typescript-gather-sources", "walk folders for nitpicker's TypeScript file list", "\
nitpicker-engine typescript-gather-sources --request <file> --out <file>"),
    internal("typescript-knip-plugins", "knip's plugin inputs of a workspace", "\
nitpicker-engine typescript-knip-plugins --dir <workspace> [--config <file>] [--production]"),
    internal("typescript-knip-unused-files", "knip's unused files of a workspace", "\
nitpicker-engine typescript-knip-unused-files --dir <workspace> [--config <file>] [--production]"),
    internal("typescript-knip-unused-exports", "knip's unused exports, types and duplicates of a workspace", "\
nitpicker-engine typescript-knip-unused-exports --dir <workspace> [--config <file>]"),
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
    internal("logic-decide", "answer shared/logic decide questions with the engine solver, one JSON line each", "\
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
    let flags: Vec<(String, &str)> = SETTINGS.iter().map(|setting| (format!("{} {}", setting.flag, setting.value.unwrap_or("")).trim_end().to_string(), setting.help)).collect();
    let width = flags.iter().map(|(flag, _)| flag.len()).max().unwrap_or(0);
    let mut text = String::from("Run settings (any command; also keys of a --run file):\n  --run <file.json>  flags as a JSON object: {\"rules\": \"A,B\", \"lombok\": true, \"custom-rules\": [\"x\", \"y\"]}\n");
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
    let width = COMMANDS.iter().map(|command| command.name.len()).max().unwrap_or(0);
    let listed = |internal: bool| -> String {
        COMMANDS.iter().filter(|command| command.internal == internal).map(|command| format!("  {:width$}  {}\n", command.name, command.summary)).collect()
    };
    format!(
        "{}\n\nUsage: nitpicker-engine <command> [flags]   (`nitpicker-engine <command> --help` for its flags)\n\nCommands:\n{}\nSteps of nitpicker's own runs:\n{}\n{}\n{}\n",
        version(), listed(false), listed(true), settings(), EXIT_STATUSES
    )
}

/// The text of `nitpicker-engine <command> --help`.
pub fn of(command: &Command) -> String {
    format!("{}: {}\n\nUsage: {}\n\nRun settings, --run <file.json> and --debug: `nitpicker-engine --help`.\n\n{}\n", command.name, command.summary, command.usage, EXIT_STATUSES)
}
