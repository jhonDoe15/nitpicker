use super::{Mentions, Outline, Words};

fn mentions(words: &[&str], text: &str) -> bool {
    let words: Words = words.iter().map(|word| (*word).to_string()).collect();
    Mentions::of(&words).is_in(text, &Outline::of(text))
}

#[test]
fn a_word_counts_only_where_it_stands_on_its_own() {
    assert!(mentions(&["load", "read"], "x; read(name)"));
    assert!(mentions(&["load"], "reload load"));
    assert!(mentions(&["load"], "import './load.mjs'"));
    assert!(!mentions(&["load", "read"], "reload(name); $read; read_all"));
}

#[test]
fn a_word_with_other_characters_is_taken_as_it_is_written() {
    assert!(mentions(&["#load"], "this.#load(name)"));
    assert!(mentions(&["load-all"], "import '../load-all'"));
    assert!(!mentions(&["load.all"], "load-all"));
    assert!(!mentions(&["load-all"], "import '../load-allow'; load(all)"));
}

#[test]
fn without_words_nothing_matches() {
    assert!(!mentions(&[], "load(name)"));
}

#[test]
fn a_letter_above_ascii_ends_a_name() {
    assert!(mentions(&["load"], "éload"));
    assert!(mentions(&["lädt"], "lädt(name)"));
}
