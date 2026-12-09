//! The command line: which subcommand runs, its flags, `--help`, `--version` and the exit statuses.
pub mod args;
pub mod help;
pub mod java;
pub mod typescript;

pub use args::{Args, fail};

/// The subcommand the arguments name and the arguments it reads. `--help` and `--version` print and exit here.
pub fn command(args: Vec<String>) -> (&'static str, Vec<String>) {
    let (name, rest) = match args.first().map(String::as_str) {
        None => {
            eprint!("{}", help::overview());
            std::process::exit(args::USAGE);
        }
        Some("--help" | "-h" | "help") => {
            match args.get(1).map(|name| help::command(name).unwrap_or_else(|| unknown_command(name))) {
                Some(command) => print!("{}", help::of(command)),
                None => print!("{}", help::overview()),
            }
            std::process::exit(args::DONE);
        }
        Some("--version" | "-V") => {
            println!("{}", help::version());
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
    (name, rest)
}

/// A first word that is not a flag, has no path separator or extension and names nothing on disk: a mistyped
/// command rather than a folder of the default Java command.
fn looks_like_command(word: &str) -> bool {
    !word.starts_with('-') && !word.contains(['/', '\\', '.']) && !std::path::Path::new(word).exists()
}

fn unknown_command(name: &str) -> ! {
    fail(&format!("unknown command {name} (`nitpicker-engine --help` lists the commands)"))
}
