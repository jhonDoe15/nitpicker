//! The command line: which subcommand runs, its flags, `--help`, `--version` and the exit statuses.
pub mod args;
pub mod help;
pub mod java;
pub mod linter;
pub mod rules;
pub mod typescript;

pub use args::{Args, fail};

/// The subcommand the arguments name and the arguments it reads. `--help` and `--version` print and exit here.
pub fn command(args: Vec<String>) -> (&'static str, Vec<String>) {
    let leading = leading_settings(&args);
    let (settings, args) = (args[..leading].to_vec(), args[leading..].to_vec());
    let (name, rest) = match args.first().map(String::as_str) {
        None if !settings.is_empty() => ("java", args),
        None => {
            eprint!("{}", help::overview());
            std::process::exit(args::USAGE);
        }
        Some("--help" | "-h" | "help") => {
            match args
                .get(1)
                .map(|name| help::command(name).unwrap_or_else(|| unknown_command(name)))
            {
                Some(command) => print!("{}", help::of(command)),
                None => print!("{}", help::overview()),
            }
            std::process::exit(args::DONE);
        }
        Some("--version" | "-V") => {
            println!("{}", help::version());
            std::process::exit(args::DONE);
        }
        Some("--build-id") => {
            println!("{}", env!("NITPICKER_ENGINE_BUILD_ID"));
            std::process::exit(args::DONE);
        }
        Some(first) => match help::command(first) {
            Some(command) => (command.name, args[1..].to_vec()),
            None if looks_like_command(first) => unknown_command(first),
            None => ("java", args),
        },
    };
    if rest.iter().any(|arg| arg == "--help" || arg == "-h") {
        print!("{}", help::of(help::command(name).expect("listed")));
        std::process::exit(args::DONE);
    }
    let rest = crate::engine::settings::take(name, [settings, rest].concat()).unwrap_or_else(|problem| fail(&problem));
    (name, rest)
}

/// How many of the first arguments are run settings, `--debug` or `--run` with their values: they may come before the
/// command's name.
fn leading_settings(args: &[String]) -> usize {
    let mut at = 0;
    while let Some(arg) = args.get(at) {
        let takes_value = match crate::engine::settings::SETTINGS
            .iter()
            .find(|setting| setting.flag == arg)
        {
            Some(setting) => setting.value.is_some(),
            None if arg == "--debug" || arg == "--run" => true,
            None => return at,
        };
        at += if takes_value { 2 } else { 1 };
    }
    args.len()
}

/// A first word that is not a flag, has no path separator or extension and names nothing on disk: a mistyped
/// command rather than a folder of the default Java command.
fn looks_like_command(word: &str) -> bool {
    !word.starts_with('-') && !word.contains(['/', '\\', '.']) && !std::path::Path::new(word).exists()
}

fn unknown_command(name: &str) -> ! {
    fail(&format!(
        "unknown command {name} (`nitpicker-engine --help` lists the commands)"
    ))
}

/// The values of `--in` and `--out`, both required.
pub fn in_and_out(command: &'static str, args: &[String]) -> (String, String) {
    let mut arguments = Args::new(command, args);
    let (mut input, mut out) = (None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--in" => input = Some(arguments.value("--in")),
            "--out" => out = Some(arguments.value("--out")),
            other => arguments.unknown(other),
        }
    }
    (arguments.required(input, "--in"), arguments.required(out, "--out"))
}
