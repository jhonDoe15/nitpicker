//! Whether code tells somebody that the work has failed.
use crate::typescript::outlived_timeout::known::callee::Callee;
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use oxc_ast::AstKind;
use regex::Regex;
use std::sync::LazyLock;

const FAILED: &str = r"(?i)\b(?:status|state|result|outcome)\s*:\s*[`'\x22]?[\w.]*(?:fail|error|timed_?out|cancel)";

fn is_match(cell: &LazyLock<Regex>, text: &str) -> bool {
    cell.is_match(text)
}

/// The code says that the work is still going on.
fn is_pending(text: &str) -> bool {
    static PENDING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)pending|still\s|processing|in[\s_-]?progress|background|queued|continu|\b202\b|accepted")
            .expect("pattern")
    });
    is_match(&PENDING, text)
}

impl<'w> World<'w> {
    /// Whether a value says that something failed: `{ ok: false }`, `{ error }`, an answer with status 504.
    pub fn is_failure(&self, value: At<'w>) -> bool {
        static ERROR_STATUS: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?i)(?:status|statusCode|code)['\x22]?\s*[:(]\s*[45]\d\d\b").expect("pattern")
        });
        static SAID: LazyLock<Regex> = LazyLock::new(|| Regex::new(FAILED).expect("pattern"));
        static ANSWER: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)json|respon|send|reply|error|fail").expect("pattern"));
        let text = value.text();
        if is_pending(text) {
            return false;
        }
        if let Some(object) = self.object(value) {
            let is_no = |name: &str| self.property(object, name).is_some_and(|value| value.text() == "false");
            let has_error =
                self.property(object, "error").is_some_and(|error| !matches!(error.text(), "null" | "undefined"));
            return is_no("ok")
                || is_no("success")
                || is_no("succeeded")
                || has_error
                || is_match(&SAID, object.text())
                || self.property(object, "isError").is_some_and(|value| value.text() == "true")
                || is_match(&ERROR_STATUS, object.text());
        }
        matches!(value.kind(), AstKind::CallExpression(_) | AstKind::NewExpression(_))
            && (is_match(&ERROR_STATUS, text)
                || is_match(&SAID, text)
                || is_match(&ANSWER, &self.called(value))
                    && value.arguments().iter().any(|given| self.is_told_no(*given)))
    }

    fn is_told_no(&self, given: At<'w>) -> bool {
        self.object(given).is_some_and(|_| self.is_failure(given))
    }

    /// Whether a statement passes the failure on: `next(error)`, `reject(error)`, `res.status(504).json(..)`, or a
    /// write that stores the state `failed`.
    pub fn tells(&self, statement: At<'w>) -> bool {
        static SAID: LazyLock<Regex> = LazyLock::new(|| Regex::new(FAILED).expect("pattern"));
        static ANSWERED: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?i)\.(?:status|sendStatus|code|writeHead)\(\s*[45]\d\d|status(?:Code)?\s*=\s*[45]\d\d")
                .expect("pattern")
        });
        let text = statement.text();
        if is_pending(text) {
            return false;
        }
        is_match(&ANSWERED, text)
            || statement.own().filter(|at| matches!(at.kind(), AstKind::CallExpression(_))).any(|call| {
                let is_passed = matches!(call.called(), "next" | "reject") && !call.arguments().is_empty();
                is_passed && call.callee().is_some_and(At::is_name)
                    || is_match(&SAID, call.text()) && self.act(call).is_some()
            })
    }

    /// Whether the code ends the process.
    pub fn ends_process(&self, code: At<'w>) -> bool {
        code.own().filter(|at| matches!(at.kind(), AstKind::CallExpression(_))).any(|call| {
            let is_exit = |name: &str| matches!(name, "process.exit" | "process.abort" | "process.kill" | "Deno.exit");
            matches!(self.callee(call), Callee::Global(name) if is_exit(name.as_str()))
                || matches!(call.called(), "shutdown" | "gracefulShutdown")
        }) || code.text().contains("process.exitCode")
    }
}
