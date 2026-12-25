//! `no-magic-numbers`: typescript-eslint's rule with the preset's options, minus the numbers our filter allows, with
//! a hint on how to name the number.
mod allowed;
mod numbers;
mod options;
mod upstream;

use crate::typescript::rules::Context;
use numbers::Number;
use options::Options;
use upstream::Report;

const RULE: &str = "no-magic-numbers";
const HINT: &str = " Name it with a module-level constant: `const SECONDS_PER_DAY = 24 * 60 * 60;` (-1, 0, 1, 2, 10, 100 and 1000, an HTTP status code such as `res.status(404)` and the digits of `toFixed(2)` are allowed). An exception fits only when the number is clear where it is.";

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let options = Options::of(context.setting(&format!("{RULE}.options")));
    let mut found = Vec::new();
    for node in view.nodes() {
        let Some(value) = Number::of_literal(node) else {
            continue;
        };
        match upstream::report_of(node, &value, &options) {
            Some(Report::NoMagic(reported, raw)) if !allowed::is_allowed(reported) => {
                found.push((
                    reported.start(),
                    reported.end(),
                    format!("No magic number: {raw}.{HINT}"),
                ));
            }
            Some(Report::UseConst(reported)) => {
                found.push((
                    reported.start(),
                    reported.end(),
                    "Number constants declarations must use 'const'.".to_string(),
                ));
            }
            _ => {}
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
