use super::{Step, Value};

pub type Stored<'s> = &'s dyn Fn(&Value) -> bool;

fn mentions(value: &Value, stored: Stored) -> bool {
    match value {
        Value::Any(ways) => ways.iter().any(|way| mentions(way, stored)),
        Value::Math(math) => mentions(&math.left, stored) || mentions(&math.right, stored),
        other => stored(other),
    }
}

pub fn changed(value: &Value, stored: Stored) -> Option<usize> {
    match value {
        Value::Any(ways) => ways.iter().find_map(|way| changed(way, stored)),
        Value::Math(math) => {
            let (left, right) = (mentions(&math.left, stored), mentions(&math.right, stored));
            match math.step {
                Step::Add if left != right => Some(math.frame),
                Step::Subtract if left && !right => Some(math.frame),
                Step::Scale => changed(&math.left, stored).or_else(|| changed(&math.right, stored)),
                _ => None,
            }
        }
        _ => None,
    }
}

pub fn stored_in(value: &Value, stored: Stored, found: &mut Vec<Value>) {
    match value {
        Value::Any(ways) => ways.iter().for_each(|way| stored_in(way, stored, found)),
        Value::Math(math) => {
            stored_in(&math.left, stored, found);
            stored_in(&math.right, stored, found);
        }
        other if stored(other) && !found.contains(other) => found.push(other.clone()),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_stored(value: &Value) -> bool {
        *value == Value::Row(0).field("points")
    }

    fn math(step: Step, left: Value, right: Value) -> Value {
        Value::math(step, left, right, 7)
    }

    #[test]
    fn a_number_that_is_added_to_or_taken_from() {
        let (points, amount) = (Value::Row(0).field("points"), Value::Parameter(1));
        let sum = math(Step::Add, amount.clone(), points.clone());
        assert_eq!(changed(&sum, &is_stored), Some(7));
        assert_eq!(changed(&Value::any([Value::Int(0), sum]), &is_stored), Some(7));
        let average = math(
            Step::Add,
            math(Step::Scale, points.clone(), Value::Int(3)),
            amount.clone(),
        );
        assert_eq!(changed(&math(Step::Scale, average, Value::Int(4)), &is_stored), Some(7));
        assert_eq!(changed(&math(Step::Subtract, points, amount), &is_stored), Some(7));
    }

    #[test]
    fn a_switch_a_share_and_a_best_score_are_no_sums() {
        let points = Value::Row(0).field("points");
        assert_eq!(
            changed(&math(Step::Subtract, Value::Int(1), points.clone()), &is_stored),
            None
        );
        let share = math(Step::Scale, points.clone(), Value::Parameter(1));
        assert_eq!(changed(&share, &is_stored), None);
        assert_eq!(changed(&math(Step::Add, points.clone(), share), &is_stored), None);
        assert_eq!(changed(&Value::any([points, Value::Parameter(1)]), &is_stored), None);
    }
}
