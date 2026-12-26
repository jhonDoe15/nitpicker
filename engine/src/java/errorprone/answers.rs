//! What a run over one file gives back: its findings, and the notes on what else Error Prone would do with the file.
use super::{CRASH, Context, HAND_BACK, LOMBOK_REWRITE, MAY_REPORT, second_pass, twice_analyzed};
use super::{lombok_crashes, lombok_rewrites, may_report};
use crate::engine::finding::Finding;

type Place = (usize, usize);

pub fn of(context: Context) -> Vec<Finding> {
    let notes = notes(&context);
    let (rewrites, moved) = if context.project.index.lombok {
        (rewrites(&context), moved_initializers(&context))
    } else {
        (Vec::new(), Vec::new())
    };
    let is_twice = twice_analyzed(context.file);
    let mut found = context.out.into_inner();
    found.retain(|finding| {
        let place = (finding.line, finding.column);
        !moved.iter().any(|(from, to)| place >= *from && place < *to)
    });
    found.extend(rewrites);
    if is_twice {
        let twice = |finding: Finding| [finding.clone(), second_pass(finding)];
        found = found.into_iter().flat_map(twice).collect();
    }
    found.extend(notes);
    found
}

fn note(context: &Context, rule: &str, message: String, (line, column): Place) -> Finding {
    Finding {
        file: context.file.path.clone(),
        line,
        column,
        rule: rule.to_string(),
        message,
        symbol: None,
        priority: None,
        arguments: None,
        end: None,
    }
}

/// The checks to leave to Error Prone, those that crash there, and the asked ones that may report something.
fn notes(context: &Context) -> Vec<Finding> {
    let may_report = context.project.request.text("--errorprone-may-report").map(|asked| {
        let asked: Vec<&str> = asked.split(',').filter(|name| !name.is_empty()).collect();
        may_report::may_report(&asked, context).join(",")
    });
    let handed = context.handed.take();
    let crashed = lombok_crashes::crashes(context, context.file.tree.root_node());
    let joined = |names: Vec<&str>| (!names.is_empty()).then(|| names.join(","));
    [
        (HAND_BACK, joined(handed)),
        (CRASH, joined(crashed)),
        (MAY_REPORT, may_report),
    ]
    .into_iter()
    .filter_map(|(rule, message)| Some(note(context, rule, message?, (1, 1))))
    .collect()
}

/// The places Lombok writes anew, which Error Prone sees in another form.
fn rewrites(context: &Context) -> Vec<Finding> {
    lombok_rewrites::rewrites(context, context.file.tree.root_node())
        .into_iter()
        .map(|rewrite| {
            let place = context.line_column(rewrite.at);
            note(context, LOMBOK_REWRITE, rewrite.feature.to_string(), place)
        })
        .collect()
}

/// The initializers Lombok moves away from their field, from where to where.
fn moved_initializers(context: &Context) -> Vec<(Place, Place)> {
    lombok_rewrites::moved_initializers(context, context.file.tree.root_node())
        .into_iter()
        .map(|(from, to)| (context.line_column(from), context.line_column(to)))
        .collect()
}
