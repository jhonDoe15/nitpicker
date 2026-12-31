use super::{PAIR_WORK_CAP, Similarity};

fn tokens(count: usize, prefix: &str) -> Vec<String> {
    (0..count).map(|index| format!("{prefix}{index}")).collect()
}

fn with(mut tokens: Vec<String>, changed: &[usize]) -> Vec<String> {
    for index in changed {
        tokens[*index] = format!("changed{index}");
    }
    tokens
}

fn after(remaining: i64, left: &[String], right: &[String], minimum: f64) -> f64 {
    let mut similarity = Similarity::new();
    similarity.remaining = remaining;
    similarity.of(left, right, minimum)
}

fn similarity(left: &[String], right: &[String], minimum: f64) -> f64 {
    Similarity::new().of(left, right, minimum)
}

/// A list and a copy of it in which every `every`th token differs.
fn spread_edits(count: usize, every: usize) -> [Vec<String>; 2] {
    let left = tokens(count, "t");
    let changed: Vec<usize> = (0..count).step_by(every).collect();
    [left.clone(), with(left, &changed)]
}

#[test]
fn is_twice_the_tokens_in_common_over_all_tokens_from_the_minimum_on() {
    let left = tokens(10, "t");
    let edited = [vec![], vec![4], vec![4, 5], vec![4, 5, 6]].map(|changed| with(left.clone(), &changed));
    assert_eq!(edited.map(|right| similarity(&left, &right, 0.8)), [1.0, 0.9, 0.8, 0.0]);
}

#[test]
fn an_empty_list_is_like_no_other() {
    let some = tokens(3, "t");
    assert_eq!([similarity(&[], &[], 0.8), similarity(&[], &some, 0.8)], [0.0, 0.0]);
}

#[test]
fn an_inserted_or_removed_run_counts_by_its_tokens() {
    let left = tokens(20, "t");
    let inserted = [&left[..7], &tokens(2, "new"), &left[7..]].concat();
    let removed = [&left[..4], &left[12..]].concat();
    let found = [
        similarity(&left, &inserted, 0.8),
        similarity(&inserted, &left, 0.8),
        similarity(&left, &removed, 0.8),
    ];
    assert_eq!(found, [40.0 / 42.0, 40.0 / 42.0, 0.0]);
}

#[test]
fn tokens_count_in_their_order() {
    let left = tokens(10, "t");
    let reversed: Vec<String> = left.iter().rev().cloned().collect();
    let turned = [&left[5..], &left[..5]].concat();
    assert_eq!(
        [reversed, turned].map(|right| similarity(&left, &right, 0.8)),
        [0.0, 0.0]
    );
}

#[test]
fn sizes_or_tokens_that_rule_out_the_minimum_end_the_comparison() {
    let (short, long) = (tokens(10, "t"), tokens(20, "t"));
    let found = [
        similarity(&short, &long, 0.8),
        similarity(&long, &short, 0.8),
        similarity(&long, &tokens(20, "u"), 0.8),
    ];
    assert_eq!(found, [0.0; 3]);
}

#[test]
fn a_changed_middle_counts_the_same_from_both_sides() {
    let around = |middle: [&str; 3]| {
        let middle = middle.map(str::to_string);
        [&tokens(30, "t")[..], &middle, &tokens(30, "s")].concat()
    };
    let (left, right) = (around(["a", "b", "c"]), around(["x", "b", "y"]));
    let found = [
        similarity(&left, &right, 0.8),
        similarity(&right, &left, 0.8),
        similarity(&left, &right, 0.99),
    ];
    assert_eq!(found, [122.0 / 126.0, 122.0 / 126.0, 0.0]);
}

#[test]
fn a_differing_middle_that_is_too_big_is_not_compared() {
    let around = |count: usize, [first, last]: [&str; 2]| {
        [&[first.to_string()][..], &tokens(count, "t"), &[last.to_string()]].concat()
    };
    let pair = |count: usize| similarity(&around(count, ["a", "b"]), &around(count, ["c", "d"]), 0.8);
    assert_eq!([pair(9000), pair(11_000)], [18_000.0 / 18_004.0, 0.0]);
}

#[test]
fn a_tiny_pair_is_compared_with_nothing_left_to_spend_and_a_large_one_is_not() {
    let ([left, right], [large, copy]) = (spread_edits(40, 20), spread_edits(3000, 20));
    let found = [
        after(0, &left, &right, 0.8),
        after(0, &large, &copy, 0.8),
        similarity(&large, &copy, 0.8),
    ];
    assert_eq!(found, [0.95, 0.0, 0.95]);
}

#[test]
fn every_pair_spends_what_the_run_may_use() {
    let word = |copy: usize, index: usize| format!("t{}", (index * (copy + 3) + copy) % 50);
    let copies: Vec<Vec<String>> = (0..12)
        .map(|copy| (0..1000).map(|index| word(copy, index)).collect())
        .collect();
    let mut similarity = Similarity::new();
    similarity.remaining = 1_000_000;
    let pairs = (0..12).flat_map(|left| (left + 1..12).map(move |right| (left, right)));
    let shares: Vec<f64> = pairs
        .map(|(left, right)| similarity.of(&copies[left], &copies[right], 0.8))
        .collect();
    assert!(
        (-PAIR_WORK_CAP..0).contains(&similarity.remaining),
        "{}",
        similarity.remaining
    );
    assert_eq!(shares.last(), Some(&0.0));
}

#[test]
fn a_large_pair_leaves_less_for_the_next() {
    let (first, second) = (spread_edits(3000, 10), spread_edits(3000, 11));
    let mut similarity = Similarity::new();
    similarity.remaining = 200_000;
    let found = [&first, &second].map(|[left, right]| similarity.of(left, right, 0.8));
    assert_eq!(found, [0.9, 0.0]);
}

#[test]
fn a_pair_past_its_own_cap_is_given_up() {
    let [left, right] = spread_edits(10_000, 6);
    assert_eq!(similarity(&left, &right, 0.8), 0.0);
}
