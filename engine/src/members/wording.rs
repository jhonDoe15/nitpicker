//! What a finding says.
use super::compare::Finding;
use super::model::Form;

pub fn message(finding: &Finding) -> String {
    let added = finding
        .added
        .iter()
        .map(|name| format!("`{name}`"))
        .collect::<Vec<_>>()
        .join(", ");
    let (name, java) = (&finding.added[0], finding.switch.file.ends_with(".java"));
    let reject = if java { "throw" } else { "call an `assertNever` helper" };
    let rejects = if java {
        "throws"
    } else {
        "calls an `assertNever` helper"
    };
    let set = &finding.set;
    let place = match finding.switch.form {
        Form::Default => {
            let case = match &finding.switch.owner {
                _ if java => format!("case {name}"),
                Some(owner) => format!("case {owner}.{name}"),
                None => format!("case '{name}'"),
            };
            return format!(
                "This change adds {added} to `{set}`, and this switch, which names every earlier member, sends it to \
                 its `default` without a word. Add a `{case}`, also when the default is right for it \
                 (`{case}: default:`), and let the default {reject} so that the next member is noticed."
            );
        }
        Form::LastBranch => "takes it in the last branch without a word",
        Form::NoBranch => "has no branch for it",
    };
    format!(
        "This change adds {added} to `{set}`, and this decision, which names every earlier member, {place}. \
         Give `{name}` a branch of its own \
         or name it beside the member it behaves like, and end with a branch \
         that {rejects} so that the next member is noticed."
    )
}
