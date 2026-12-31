use std::io::{BufWriter, Write as _};
use std::process::{ExitCode, Termination as _};

use oxlint::cli::{CliRunner, init_tracing, lint_command};

pub fn run(args: &[String]) -> ExitCode {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let command = match lint_command().run_inner(args.as_slice()) {
        Ok(command) => command,
        Err(failure) => {
            failure.print_message(100);
            return ExitCode::from(u8::try_from(failure.exit_code()).unwrap_or(1));
        }
    };
    abort_on_panic();
    init_tracing();
    command.handle_threads();
    let mut stdout = BufWriter::new(std::io::stdout());
    let mut stderr = BufWriter::new(std::io::stderr());
    let status = CliRunner::new(command, None).run(&mut stdout, &mut stderr).report();
    match stdout.flush().and_then(|()| stderr.flush()) {
        Ok(()) => status,
        Err(_) => ExitCode::FAILURE,
    }
}

fn abort_on_panic() {
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        report(panic);
        std::process::abort();
    }));
}
