use super::super::scope::File;
use super::arms::{Side, arms, side_of};
use super::{Choice, Value};

fn branches(file: &File, choice: u32) -> (Option<u32>, Option<u32>) {
    (
        file.view.field(choice, "consequence"),
        file.view.field(choice, "alternative"),
    )
}

pub fn of_condition(file: &File, choice: u32, good: bool, is_one_enough: bool) -> Choice {
    let (yes, no) = branches(file, choice);
    let (worked, failed) = if good { (yes, no) } else { (no, yes) };
    if is_one_enough {
        return Choice {
            failed: vec![failed, worked],
            worked: vec![worked, failed],
            is_one_enough,
        };
    }
    Choice {
        failed: vec![failed],
        worked: vec![worked],
        is_one_enough,
    }
}

pub fn of_let(file: &File, choice: u32, condition: u32, value: Value, in_chain: bool) -> Option<Choice> {
    let pattern = file.view.field(condition, "pattern")?;
    let (yes, no) = branches(file, choice);
    let found = match side_of(&file.view, pattern, value) {
        Side::Failed if in_chain => Choice {
            failed: vec![yes, no],
            worked: vec![no],
            is_one_enough: true,
        },
        Side::Failed => Choice {
            failed: vec![yes],
            worked: vec![no],
            is_one_enough: false,
        },
        Side::Worked => Choice {
            failed: vec![no],
            worked: vec![yes],
            is_one_enough: false,
        },
        Side::OtherFailure => Choice {
            failed: vec![no],
            worked: vec![no],
            is_one_enough: false,
        },
        Side::Either => return None,
    };
    Some(found)
}

pub fn of_match(file: &File, matched: u32, value: Value) -> Choice {
    let mut found = Choice::default();
    for arm in arms(file, matched, value) {
        if matches!(arm.side, Side::Failed | Side::Either) {
            found.failed.push(arm.value);
        }
        if matches!(arm.side, Side::Worked | Side::Either) {
            found.worked.push(arm.value);
        }
    }
    found
}
