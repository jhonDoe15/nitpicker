//! The structure check as one runner: the limits, the rules over all modules of a project and the checks that need the
//! compiler's types.
use super::project::links::Links;
use super::{limits, project as modules, typed};
use crate::project::rows::Report;
use crate::typescript::runner::Project;

pub fn run(project: &Project, report: &mut Report) -> Result<(), String> {
    let exceptions = project.exceptions()?;
    let links = Links::of(&project.root).map_err(|problem| format!("cannot read the project: {problem}"))?;
    let (read, judged) = std::thread::scope(|scope| {
        // The compiler answers slowly, and a thread of the pool that waits for it would keep the others from their work.
        let judged = scope.spawn(|| typed::rows(project, &exceptions));
        let read = rayon::join(
            || limits::rows(project, &links, &exceptions),
            || modules::rows(project, &links, &exceptions),
        );
        (read, judged.join())
    });
    let (limits, reused) = read;
    let limits = limits?;
    let judged = judged.unwrap_or_else(|_| Err("the typed checks stopped".to_string()))?;
    let rows = [limits.before, reused?, limits.after, judged.rows].concat();
    rows.into_iter().for_each(|row| report.add(row));
    judged.failures.into_iter().for_each(|row| report.fail(row));
    Ok(())
}
