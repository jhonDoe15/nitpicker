use super::field::Empty;

fn test(value: &str) -> String {
    format!("Test whether it was given: `{value} !== undefined`.")
}

pub fn skipped(value: &str, empty: Empty, does_more: bool, instead: Option<&str>) -> String {
    let lost = empty.said();
    let result = match instead {
        Some(other) => format!("`{other}` is used instead"),
        None => "the old value stays".to_string(),
    };
    let fix = if does_more {
        format!("Move the assignment out of this block and test there whether it was given: `{value} !== undefined`.")
    } else {
        test(value)
    };
    format!("`{value}` is saved only when it is truthy, so a given {lost} is ignored and {result}. {fix}")
}

pub fn searched(value: &str, empty: Empty) -> String {
    let lost = empty.said();
    format!(
        "`{value}` is searched for only when it is truthy, so a given {lost} returns everything. {}",
        test(value)
    )
}

pub fn refused(value: &str, empty: Empty) -> String {
    format!(
        "`!{value}` refuses a given {} as if it was missing. Test whether it was given: `{value} === undefined`.",
        empty.said()
    )
}

pub fn always(written: &str, value: &str) -> String {
    let start = format!("`{written}` is always `true`, so a given `false` is ignored.");
    if written == format!("{value} || true") && !value.starts_with('!') && !value.contains(['=', '<', '>']) {
        format!("{start} Write `{value} ?? true`.")
    } else {
        format!("{start} Drop the `|| true`, or test what was meant.")
    }
}

pub fn left_out(written: &str, value: &str, empty: Empty) -> String {
    format!(
        "`{written}` leaves out a given {}, so the old value stays. Write `{value}`.",
        empty.said()
    )
}

pub fn replaced(written: &str, empty: Empty, result: &str, rest: &[&str], converted: bool) -> String {
    let start = format!("`{written}` treats a given {} as not given and {result}.", empty.said());
    if converted {
        return format!(
            "{start} `??` does not replace `NaN`, so test whether the text was given before it is \
                        converted."
        );
    }
    format!("{start} Write `{}`.", rest.join(" ?? "))
}

pub fn dropped(written: &str, empty: Empty, field: &str) -> String {
    format!(
        "`{written}` drops a given {} in `{field}`, so the old value stays. Drop only the fields that are \
         `undefined`.",
        empty.said()
    )
}
