//! The settings of a Java run that no other language reads: the class path and module path of the compile, the
//! release, Lombok and Android. The flags are parsed here; the engine keeps them in `Options::language`.
use crate::cli::Args;
use crate::engine::Options;
use std::path::PathBuf;
use std::sync::LazyLock;

#[derive(Default)]
pub struct Settings {
    pub classpath: Vec<PathBuf>,
    /// The entries of `--classpath` that SpotBugs can load (`--spotbugs-classpath`). `None`: all of them. Classes of the
    /// other entries are hidden from the `_seen` lookups of the type index. An empty list hides every entry.
    pub spotbugs_classpath: Option<Vec<PathBuf>>,
    /// The module path of the compile (`--module-path`): looked up before the class path, and each module's declaration is read.
    pub module_path: Vec<PathBuf>,
    /// The Java release the sources are compiled for (`--release`), when it is older than the JDK: the library of that
    /// release is used.
    pub release: Option<u32>,
    /// The Java language level of the sources (`-source`), when no `--release` gives it.
    pub source: Option<u32>,
    /// javac ran Lombok over the sources: source classes have the members Lombok writes, and `val` infers a local's type.
    pub lombok: bool,
    /// The Lombok version of the processor path (`--lombok-version`, the `Lombok-Version` line of the jar's manifest).
    pub lombok_version: Option<String>,
    /// The build's class directories for the sources: with `lombok`, the members Lombok wrote are read from them.
    pub classes: Vec<PathBuf>,
    /// `--audit-calls`: class directories whose invoke instructions the `_CallAudit` rule compares with the methods the
    /// engine resolves, line by line. A development mode; not part of a normal run.
    pub audit_calls: Vec<PathBuf>,
    /// The compile runs with `-XDandroidCompatible=true`.
    pub android_compatible: bool,
}

static UNSET: LazyLock<Settings> = LazyLock::new(Settings::default);

impl Settings {
    /// The Java settings of a run; the defaults when it has none.
    pub fn of(options: &Options) -> &Settings {
        debug_assert!(
            options.language.is_none() || options.language::<Settings>().is_some(),
            "the settings of another language"
        );
        options.language::<Settings>().unwrap_or(&UNSET)
    }

    /// Options that hold these settings and no others.
    #[cfg(test)]
    pub fn options(self) -> Options {
        Options {
            language: Some(Box::new(self)),
            ..Options::default()
        }
    }
}

fn java(options: &mut Options) -> &mut Settings {
    options.language_mut::<Settings>()
}

/// Takes one Java flag and its value into the run's settings; false when `argument` is no Java flag.
pub fn argument(arguments: &mut Args, argument: &str, options: &mut Options) -> bool {
    match argument {
        "--classpath" => java(options).classpath.extend(arguments.paths("--classpath")),
        "--module-path" => java(options).module_path.extend(arguments.paths("--module-path")),
        "--spotbugs-classpath" => java(options)
            .spotbugs_classpath
            .get_or_insert_with(Vec::new)
            .extend(arguments.paths("--spotbugs-classpath")),
        "--classes" => java(options).classes.extend(arguments.paths("--classes")),
        "--audit-calls" => java(options).audit_calls.extend(arguments.paths("--audit-calls")),
        "--lombok" => java(options).lombok = true,
        "--lombok-version" => java(options).lombok_version = Some(arguments.value("--lombok-version")),
        "--android-compatible" => java(options).android_compatible = true,
        "--release" => java(options).release = Some(arguments.number("--release")),
        "--source" => {
            let level = arguments.value("--source");
            let parsed = level.trim_start_matches("1.").parse();
            java(options).source =
                Some(parsed.unwrap_or_else(|_| {
                    crate::cli::fail(&format!("java: --source needs a Java level, not {level:?}"))
                }));
        }
        _ => return false,
    }
    true
}
