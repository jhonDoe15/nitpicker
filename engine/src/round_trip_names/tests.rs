use super::{DIRECTIONS, Member, round_trip_pairs};

const PYTHON_PAIRS: &str = include_str!("../../../languages/python/rules/honesty/round_trips/pairs.py");

fn members(names: &[&str]) -> Vec<Member<()>> {
    (1..)
        .zip(names)
        .map(|(line, name)| Member {
            name: (*name).to_string(),
            line,
            value: (),
        })
        .collect()
}

#[test]
fn uses_the_direction_words_of_the_python_rule() {
    let block = PYTHON_PAIRS
        .split("DIRECTIONS = (\n")
        .nth(1)
        .and_then(|rest| rest.split("\n)").next());
    let shown = DIRECTIONS.map(|[first, second]| format!("    (\"{first}\", \"{second}\"),"));
    assert_eq!(block, Some(shown.join("\n").as_str()));
}

#[test]
fn keeps_the_first_of_two_halves_and_skips_to_string_and_lone_directions() {
    let members = members(&[
        "encodeName",
        "encode_name",
        "decodeName",
        "toString",
        "fromString",
        "to",
        "from",
    ]);
    let pairs = round_trip_pairs(&members);
    let lines: Vec<_> = pairs.iter().map(|pair| (pair.earlier.line, pair.later.line)).collect();
    assert_eq!(lines, [(1, 3)]);
}

#[test]
fn runs_parse_on_the_output_of_format() {
    let members = members(&["formatDate", "parseDate"]);
    let pairs = round_trip_pairs(&members);
    assert_eq!(
        (pairs[0].inner.name.as_str(), pairs[0].outer.name.as_str()),
        ("formatDate", "parseDate")
    );
}

#[test]
fn pairs_nothing_from_a_name_without_words() {
    assert!(round_trip_pairs(&members(&["$$", "__"])).is_empty());
}
