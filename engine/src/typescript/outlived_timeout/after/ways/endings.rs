//! Whether code ends the process.
use crate::typescript::outlived_timeout::known::callee::Callee;
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use oxc_ast::AstKind;

impl<'w> World<'w> {
    /// Whether the code ends the process.
    pub fn ends_process(&self, code: At<'w>) -> bool {
        code.own()
            .filter(|at| matches!(at.kind(), AstKind::CallExpression(_)))
            .any(|call| {
                let is_exit =
                    |name: &str| matches!(name, "process.exit" | "process.abort" | "process.kill" | "Deno.exit");
                matches!(self.callee(call), Callee::Global(name) if is_exit(name.as_str()))
                    || matches!(call.called(), "shutdown" | "gracefulShutdown")
            })
            || code.text().contains("process.exitCode")
    }
}
