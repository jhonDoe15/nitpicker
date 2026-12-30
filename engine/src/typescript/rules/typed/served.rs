//! The typed rules of a `typescript-lint` call, run on the run's shared compiler server (`typescript-typed-serve`)
//! instead of a compiler of the call's own. The call lints with its untyped rules itself, hands the files its typed
//! rules run on to the server, and gets their findings back in the answer; when no server answers, it opens its own
//! compiler as before.
use super::sessions;
use super::types::Types;
use crate::engine::finding::Finding;
use crate::typescript::rules::support::fixes::{Offered, Resolved};
use crate::typescript::rules::{self, Listed, Reported, Setting};
use crate::typescript::strings::Halves;
use crate::typescript::typed::serve::{self, Answer, Kept, absolute};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::path::Path;
use std::time::Instant;

/// The `command` of a served lint call.
pub const COMMAND: &str = "typescript-lint";

/// The status the run's server answers when a call ran past its time limit: running the rules again alone would
/// take as long, so the files go back to the plugin rules.
const OVER_TIME: i32 = 1;

/// A file of a served call: the path to read, the path to report, and which of the call's settings lists is its own.
/// Most files of a project share one list, so each distinct list is sent once.
pub type ServedFile = (String, String, usize);

/// The files of a call with each distinct settings list once, as the call sends them.
fn shared_settings(files: &[&Listed]) -> (Vec<ServedFile>, Vec<Vec<String>>) {
    let mut lists: Vec<Vec<String>> = Vec::new();
    let mut known: std::collections::HashMap<&[Setting], usize> = std::collections::HashMap::new();
    let served = files
        .iter()
        .map(|file| {
            let index = *known.entry(file.settings.as_slice()).or_insert_with(|| {
                lists.push(file.settings.iter().map(ToString::to_string).collect());
                lists.len() - 1
            });
            (absolute(&file.path), file.display.clone(), index)
        })
        .collect();
    (served, lists)
}

/// The files of a served call with their settings again, or the index no settings list has.
fn with_settings(files: Vec<ServedFile>, lists: &[Vec<String>]) -> Result<Vec<Listed>, usize> {
    let shared = |list: &Vec<String>| list.iter().map(|setting| Setting::from(setting.as_str())).collect();
    let lists: Vec<Vec<Setting>> = lists.iter().map(shared).collect();
    files
        .into_iter()
        .map(|(path, display, index)| {
            lists
                .get(index)
                .map(|settings| Listed {
                    path,
                    display,
                    settings: settings.clone(),
                })
                .ok_or(index)
        })
        .collect()
}

/// A finding as the server sends it back, every field of `Reported` kept.
#[derive(Serialize, Deserialize)]
struct Sent {
    file: String,
    line: usize,
    column: usize,
    rule: String,
    message: String,
    symbol: Option<String>,
    priority: Option<u8>,
    arguments: Option<Vec<String>>,
    finding_end: Option<(usize, usize)>,
    end: Option<(usize, usize)>,
    conditions: Vec<(String, String)>,
    fix: Option<Resolved>,
    suggest: Vec<(String, String, Resolved)>,
    silenced_over: Option<[(usize, usize); 2]>,
    halves: Option<Halves>,
}

fn sent(reported: Reported) -> Sent {
    let Reported {
        finding,
        end,
        conditions,
        offered,
        silenced_over,
        halves,
    } = reported;
    let Finding {
        file,
        line,
        column,
        rule,
        message,
        symbol,
        priority,
        arguments,
        end: finding_end,
    } = finding;
    Sent {
        file,
        line,
        column,
        rule,
        message,
        symbol,
        priority,
        arguments,
        finding_end,
        end,
        conditions,
        fix: offered.fix,
        suggest: offered.suggest,
        silenced_over,
        halves,
    }
}

fn received(sent: Sent) -> Reported {
    let Sent {
        file,
        line,
        column,
        rule,
        message,
        symbol,
        priority,
        arguments,
        finding_end,
        end,
        conditions,
        fix,
        suggest,
        silenced_over,
        halves,
    } = sent;
    let finding = Finding {
        file,
        line,
        column,
        rule,
        message,
        symbol,
        priority,
        arguments,
        end: finding_end,
    };
    Reported {
        finding,
        end,
        conditions,
        offered: Offered { fix, suggest },
        silenced_over,
        halves,
    }
}

/// What the server answered for the typed rules: their findings, or why it gives no types (the project does not load
/// there, or the call ran past the server's time limit). `None` when no server answered or it failed some other way;
/// the call then runs the typed rules itself.
pub fn forward(
    address: &str,
    (compiler, project): (&Path, &str),
    selected: &[&str],
    files: &[&Listed],
) -> Option<Result<Vec<Reported>, String>> {
    let args = [
        "--compiler".to_string(),
        absolute(&compiler.to_string_lossy()),
        "--project".to_string(),
        absolute(project),
        "--rules".to_string(),
        selected.join(","),
    ];
    let (files, settings) = shared_settings(files);
    let job = serde_json::json!({ "command": COMMAND, "args": args, "files": files, "settings": settings });
    let answer = serve::forward_job(address, &job).ok()?;
    match answer.status {
        0 => {
            let findings: Vec<Sent> = serde_json::from_value(answer.findings?).ok()?;
            eprintln!("{}", answer.stderr);
            Some(Ok(findings.into_iter().map(received).collect()))
        }
        serve::TYPES_UNAVAILABLE | OVER_TIME => Some(Err(answer.stderr)),
        _ => None,
    }
}

/// The typed rules' findings: from the run's shared server when one answers at `server`, else against up to
/// `sessions` compilers of this call's own. Without the compiler's types each file gets a `!types` row.
pub fn findings(
    files: &[&Listed],
    selection: &rules::Selection,
    (compiler, project): (&Path, &str),
    (server, sessions): (Option<&str>, usize),
) -> Vec<Reported> {
    if files.is_empty() {
        return Vec::new();
    }
    match server.and_then(|address| forward(address, (compiler, project), selection.names(), files)) {
        Some(Ok(findings)) => findings,
        Some(Err(reason)) => {
            eprintln!("{reason}");
            rules::without_types(files, selection.names(), sessions::NOT_OPENED)
        }
        None => {
            let sessions = sessions::useful(sessions, files.len());
            sessions::findings(|| Some((files, selection)), (compiler, project), sessions, None).0
        }
    }
}

struct Call {
    compiler: std::path::PathBuf,
    project: String,
    rules: Vec<String>,
}

fn parse(args: &[String]) -> Result<Call, String> {
    let (mut compiler, mut project, mut rules) = (None, None, None);
    let mut values = args.iter();
    while let Some(name) = values.next() {
        let value = values.next().cloned().ok_or_else(|| format!("{name} needs a value"))?;
        match name.as_str() {
            "--compiler" => compiler = Some(std::path::PathBuf::from(value)),
            "--project" => project = Some(value),
            "--rules" => {
                rules = Some(
                    value
                        .split(',')
                        .filter(|name| !name.is_empty())
                        .map(String::from)
                        .collect::<Vec<_>>(),
                );
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }
    match (compiler, project, rules) {
        (Some(compiler), Some(project), Some(rules)) if !rules.is_empty() => Ok(Call {
            compiler,
            project,
            rules,
        }),
        _ => Err("a served typescript-lint call needs --compiler, --project and --rules".to_string()),
    }
}

/// Runs the typed rules of a forwarded call on the kept server, which is kept again afterwards.
pub fn answer(
    args: &[String],
    (files, settings): (Vec<ServedFile>, Vec<Vec<String>>),
    kept: &mut Option<Kept>,
) -> Answer {
    let started = Instant::now();
    let call = match parse(args) {
        Ok(call) => call,
        Err(error) => return Answer::failed(serve::BAD_REQUEST, error),
    };
    if let Some(unknown) = rules::unknown(&call.rules).first() {
        return Answer::failed(serve::BAD_REQUEST, format!("unknown rule {unknown}"));
    }
    let selection = rules::selected(Some(call.rules.as_slice()));
    let listed = match with_settings(files, &settings) {
        Ok(listed) => listed,
        Err(index) => return Answer::failed(serve::BAD_REQUEST, format!("no settings list {index}")),
    };
    let session = match serve::session_for(&call.compiler, &call.project, kept) {
        Ok(session) => session,
        Err(error) => return Answer::failed(serve::TYPES_UNAVAILABLE, format!("types unavailable: {error}")),
    };
    let types = RefCell::new(Types::on(session));
    let findings = rules::typed::sessions::typed_findings(&listed.iter().collect::<Vec<_>>(), &selection, &types);
    let session = types.into_inner().into_session();
    let counts = serde_json::to_string(&session.counts()).unwrap_or_default();
    *kept = Some(Kept::of(&call.compiler, session));
    let stderr = format!(
        "{} typed files, {} findings; {:.0} ms; {counts}",
        listed.len(),
        findings.len(),
        started.elapsed().as_secs_f64() * 1e3
    );
    let findings: Vec<Sent> = findings.into_iter().map(sent).collect();
    Answer {
        status: 0,
        stderr,
        report: None,
        findings: Some(serde_json::to_value(findings).expect("json")),
        id: None,
    }
}

#[cfg(test)]
#[path = "served_tests.rs"]
mod tests;
