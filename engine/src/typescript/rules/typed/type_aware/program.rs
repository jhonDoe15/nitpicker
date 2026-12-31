//! Whether the session's program answers for a file as the linter inside tsrs would. That linter reports a config
//! error instead of linting, and it lints a file that the config does not list with options of its own.
use tsrs_ast::SourceFile;
use tsrs_compiler::Program;
use tsrs_core::P;

/// Whether the session's program is one that linter would lint, once it has been asked.
#[derive(Default)]
pub struct Programs {
    is_accepted: Option<bool>,
}

fn has_no_config_error(program: &'static Program) -> bool {
    program.command_line().errors.is_empty()
        && program.get_config_file_parsing_diagnostics().is_empty()
        && program.get_program_diagnostics().is_empty()
}

impl Programs {
    /// The file, when the program's config lists it and has no error.
    pub fn linted_as_root(&mut self, program: &'static Program, path: &str) -> Option<P<SourceFile>> {
        let accepted = *self.is_accepted.get_or_insert_with(|| has_no_config_error(program));
        let file = program.get_source_file(path).filter(|_| accepted)?;
        let listed = program.command_line().file_names_by_path().contains_key(file.path());
        (listed && !file.is_content_mapped()).then_some(file)
    }
}
