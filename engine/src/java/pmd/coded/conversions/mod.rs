//! Ports of PMD's rules on values that need no conversion of their own, with what they share: PMD's `ExprContext`, the
//! type the place of an expression asks for, and the conversions that lead there.
mod boxing;
mod casts;
mod context;
mod diamond;

use super::Port;

pub fn port(class: &str) -> Option<Port> {
    Some(match class {
        "UnnecessaryBoxingRule" => boxing::unnecessary_boxing,
        "UnnecessaryCastRule" => casts::unnecessary_cast,
        "UseDiamondOperatorRule" => diamond::use_diamond_operator,
        _ => return None,
    })
}
