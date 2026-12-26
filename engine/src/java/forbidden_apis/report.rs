//! One violation as forbiddenapis prints it: the description (several lines when a method descriptor holds several
//! banned types), then `  in <class> (<where>)`, every line behind `ERROR: `.
use std::fmt::Write as _;

pub struct Violation {
    pub group: u32,
    pub target: Option<(String, String)>,
    pub message: String,
    pub location: String,
    pub line: i32,
}

pub fn render(class: &str, source: Option<&str>, violation: &Violation) -> String {
    let place = match (source, violation.line) {
        (Some(source), line) if line >= 0 => format!("{source}:{line}"),
        (Some(source), _) => format!("{source}, {}", violation.location),
        (None, _) => violation.location.clone(),
    };
    let mut text = String::new();
    for line in violation.message.split('\n') {
        let _ = writeln!(text, "ERROR: {line}");
    }
    let _ = writeln!(text, "ERROR:   in {class} ({place})");
    text
}

/// What the violations of a class end as: reported at the group of the method that holds a lambda, without the groups
/// a suppression annotation covers, ordered by group and then by line (declarations, with no line, first).
pub fn settle(
    mut violations: Vec<Violation>,
    lambdas: &std::collections::HashMap<(String, String), u32>,
    suppressed: &std::collections::HashSet<u32>,
) -> Vec<Violation> {
    for violation in &mut violations {
        if let Some(group) = violation.target.as_ref().and_then(|target| lambdas.get(target)) {
            violation.group = *group;
        }
    }
    violations.retain(|violation| !suppressed.contains(&violation.group));
    violations.sort_by_key(|violation| (violation.group, violation.line));
    violations
}
