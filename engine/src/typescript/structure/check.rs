//! The structure check as one runner: the limits and the rules over all modules of a project.
use super::project::links::Links;
use super::{limits, project as modules};
use crate::project::rows::Report;
use crate::typescript::runner::Project;

pub fn run(project: &Project, report: &mut Report) -> Result<(), String> {
    let exceptions = project.exceptions()?;
    let links = Links::of(&project.root).map_err(|problem| format!("cannot read the project: {problem}"))?;
    let (limits, reused) = rayon::join(
        || limits::rows(project, &links, &exceptions),
        || modules::rows(project, &links, &exceptions),
    );
    let limits = limits?;
    let rows = [limits.before, reused?, limits.after].concat();
    rows.into_iter().for_each(|row| report.add(row));
    Ok(())
}
