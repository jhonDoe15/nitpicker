//! `--audit-calls <class dirs>`, a development mode: for every method call in a source file, the method the engine
//! resolves against the invoke instructions (`invokevirtual`, `invokespecial`, `invokestatic`, `invokeinterface`)
//! javac wrote on the same line of the file's class files. The build's own class files hold javac's answers, so no
//! Error Prone run is needed to cross-check the type index. A call is matched by name and erased descriptor; owners
//! are not compared (javac writes the qualifying type, the engine the declaring one). Constructors, method
//! references and `invokedynamic` are not audited.
//!
//! One `_CallAudit` row per call that differs, that the engine left unresolved or that has no instruction on its
//! line, and a "no class file" row for a file without class files. The counts of everything compared go to the
//! report as `callAudit` (see `counts`).
use super::processor_audit::{binary_name, class_file};
use crate::engine::source::{SourceFile, walk};
use crate::engine::{FileRule, Project, finding::Finding};
use crate::java::types::classfile::descriptor_method;
use crate::java::types::compiled::Call;
use crate::java::types::model::Type;
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, Resolver};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};

const RULE: &str = "_CallAudit";
static MATCHED: AtomicUsize = AtomicUsize::new(0);
static DIFFER: AtomicUsize = AtomicUsize::new(0);
static UNRESOLVED: AtomicUsize = AtomicUsize::new(0);
static UNMATCHED: AtomicUsize = AtomicUsize::new(0);

/// What the audit counted over the run, for the report.
pub fn counts() -> serde_json::Value {
    let (matched, differ, unresolved, unmatched) = (
        MATCHED.load(Ordering::Relaxed),
        DIFFER.load(Ordering::Relaxed),
        UNRESOLVED.load(Ordering::Relaxed),
        UNMATCHED.load(Ordering::Relaxed),
    );
    serde_json::json!({ "compared": matched + differ + unresolved + unmatched, "matched": matched, "differ": differ, "unresolved": unresolved, "unmatched": unmatched })
}

#[derive(Debug, PartialEq)]
enum Verdict {
    Matched,
    Differ(String),
    Unresolved(String),
    Unmatched(String),
}

/// What javac wrote on the call's line against what the engine resolved: `(declaring class, parameters, return)`.
fn verdict(resolved: Option<(&str, &[Type], &Type)>, name: &str, on_line: &[&Call]) -> Verdict {
    let same_name: Vec<&&Call> = on_line.iter().filter(|call| call.name == name).collect();
    let javac = |call: &Call| format!("{}.{}{}", call.owner, call.name, call.descriptor);
    let Some((declaring, parameters, returns)) = resolved else {
        return Verdict::Unresolved(match same_name.first() {
            Some(call) => format!("unresolved: javac {}", javac(call)),
            None => "unresolved: no instruction".to_string(),
        });
    };
    let shown = parameters.iter().map(Type::name).collect::<Vec<_>>().join(",");
    let Some(first) = same_name.first() else {
        return Verdict::Unmatched(format!("no instruction: engine {declaring}.{name}({shown})"));
    };
    let agrees = |call: &Call| {
        if matches!(
            call.owner.as_str(),
            "java.lang.invoke.MethodHandle" | "java.lang.invoke.VarHandle"
        ) {
            return true;
        }
        let Some((written, result)) = descriptor_method(&call.descriptor) else {
            return false;
        };
        written.len() == parameters.len()
            && written
                .iter()
                .zip(parameters)
                .all(|(left, right)| left.erased().name() == right.erased().name())
            && result.erased().name() == returns.erased().name()
    };
    if same_name.iter().any(|call| agrees(call)) {
        Verdict::Matched
    } else {
        Verdict::Differ(format!(
            "differs: engine {declaring}.{name}({shown}); javac {}",
            javac(first)
        ))
    }
}

pub struct CallAudit;

impl FileRule for CallAudit {
    fn id(&self) -> &'static str {
        RULE
    }
    fn needs_project(&self) -> bool {
        true
    }
    fn check(&self, _file: &SourceFile, _out: &mut Vec<Finding>) {}
    fn check_in(&self, file: &SourceFile, project: &Project, out: &mut Vec<Finding>) {
        let Some(project) = project.downcast_ref::<JavaProject>() else {
            return;
        };
        if project.audit_classes.is_empty() {
            return;
        }
        let row = |line: usize, column: usize, message: String| Finding {
            file: file.path.clone(),
            line,
            column,
            rule: RULE.to_string(),
            message,
            symbol: None,
            priority: None,
            arguments: None,
            end: None,
        };
        let scope = FileScope::of(file);
        let mut by_line: HashMap<usize, Vec<Call>> = HashMap::new();
        let mut found = false;
        let mut names: Vec<&String> = scope.names.values().collect();
        names.sort();
        names.dedup();
        for name in names {
            let Some(class) = class_file(&binary_name(&scope.package, name), &project.audit_classes) else {
                continue;
            };
            found = true;
            for call in class
                .methods
                .iter()
                .flat_map(|method| &method.calls)
                .filter(|call| call.name != "<init>")
            {
                by_line.entry(call.line).or_default().push(call.clone());
            }
        }
        if !found {
            out.push(row(1, 1, "no class file".to_string()));
            return;
        }
        let resolver = Resolver::new(&project.index, file, &scope);
        walk(file.tree.root_node(), |node| {
            if node.kind() != "method_invocation" {
                return;
            }
            let (Some(name), Some(arguments)) =
                (node.child_by_field_name("name"), node.child_by_field_name("arguments"))
            else {
                return;
            };
            // javac positions a call at its opening parenthesis.
            let line = arguments.start_position().row + 1;
            let on_line: Vec<&Call> = by_line
                .get(&line)
                .map(|calls| calls.iter().collect())
                .unwrap_or_default();
            let resolved = resolver.resolve_call(node);
            let answer = verdict(
                resolved.as_ref().map(|call| {
                    (
                        call.declaring.as_str(),
                        call.method.parameters.as_slice(),
                        &call.method.returns,
                    )
                }),
                file.text_of(name),
                &on_line,
            );
            let (counter, message) = match answer {
                Verdict::Matched => (&MATCHED, None),
                Verdict::Differ(message) => (&DIFFER, Some(message)),
                Verdict::Unresolved(message) => (&UNRESOLVED, Some(message)),
                Verdict::Unmatched(message) => (&UNMATCHED, Some(message)),
            };
            counter.fetch_add(1, Ordering::Relaxed);
            if let Some(message) = message {
                let place = node.start_position();
                out.push(row(place.row + 1, place.column + 1, message));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(owner: &str, name: &str, descriptor: &str) -> Call {
        Call {
            is_static: false,
            owner: owner.into(),
            name: name.into(),
            descriptor: descriptor.into(),
            line: 5,
        }
    }
    fn string() -> Type {
        Type::class("java.lang.String")
    }

    #[test]
    fn same_name_and_erased_descriptor_match() {
        let javac = call("java.io.PrintStream", "println", "(Ljava/lang/String;)V");
        assert_eq!(
            verdict(
                Some(("java.io.PrintStream", &[string()], &Type::Primitive("void"))),
                "println",
                &[&javac]
            ),
            Verdict::Matched
        );
    }

    #[test]
    fn another_descriptor_differs() {
        let javac = call("java.io.PrintStream", "println", "(Ljava/lang/Object;)V");
        let Verdict::Differ(message) = verdict(
            Some(("java.io.PrintStream", &[string()], &Type::Primitive("void"))),
            "println",
            &[&javac],
        ) else {
            panic!("differs")
        };
        assert_eq!(
            message,
            "differs: engine java.io.PrintStream.println(java.lang.String); javac java.io.PrintStream.println(Ljava/lang/Object;)V"
        );
    }

    #[test]
    fn nothing_resolved_is_named_with_javacs_answer_or_the_lack_of_one() {
        let javac = call("p.Helper", "make", "()Lp/Helper;");
        assert_eq!(
            verdict(None, "make", &[&javac]),
            Verdict::Unresolved("unresolved: javac p.Helper.make()Lp/Helper;".into())
        );
        assert_eq!(
            verdict(None, "make", &[]),
            Verdict::Unresolved("unresolved: no instruction".into())
        );
    }

    #[test]
    fn a_resolved_call_without_an_instruction_of_its_name_is_unmatched() {
        let other = call("p.A", "other", "()V");
        assert_eq!(
            verdict(Some(("p.A", &[], &Type::Primitive("void"))), "make", &[&other]),
            Verdict::Unmatched("no instruction: engine p.A.make()".into())
        );
    }

    #[test]
    fn method_handle_calls_match_by_name() {
        let javac = call(
            "java.lang.invoke.MethodHandle",
            "invoke",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
        );
        assert_eq!(
            verdict(
                Some(("java.lang.invoke.MethodHandle", &[], &Type::Primitive("void"))),
                "invoke",
                &[&javac]
            ),
            Verdict::Matched
        );
    }
}
