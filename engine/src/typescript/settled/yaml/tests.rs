use super::{DataLayout, is_settled};

fn kept(text: &str) -> bool {
    let layout = DataLayout {
        width: 40,
        is_plain: true,
        single_quote: true,
    };
    is_settled(text, &layout)
}

#[test]
fn a_block_style_file_is_kept() {
    for text in [
        "a: 1\n",
        "# head\n\na: 1\n",
        "on:\n  push:\n    branches: []\n\n# note\njobs:\n  - name: a b\n    run: |\n      echo  1\n\n      \
         echo 2\n  - 'x'\n",
        "- a\n- b: ${{ c }}\n  d:\n    e: 1\n",
        "a:\n  # note\n  - b\nc: 2\n",
        "'200':\n  'a b': 1\n  e:\n    - 'c': d\n",
        "a: >\n  b\n    c\n\n  d\ne: >-\n  f\n",
        "a: word word word word word word word word\n",
        "- wwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwww: word\n",
        "/a/{id}; b=c, d:\n  a: 1\n",
        "a: '\\w \"x\"'\nb: \"\\n\"\nc: \"it's\"\nd: 'say \"a\" ''b'' c'\n",
    ] {
        assert!(kept(text), "{text}");
    }
}

#[test]
fn another_form_is_left_to_prettier() {
    for text in [
        "a:  1\n",
        "a : 1\n",
        "a: 1 \n",
        "a: 1\n\n\nb: 2\n",
        "\na: 1\n",
        "a: 1\n\n",
        "a: 1",
        "a:\n    b: 1\n",
        "a:\n- b\n",
        "a:\n\n  b: 1\n",
        "-   a\n",
        "- - a\n",
        "a: \"b\"\n",
        "a: { b: 1 }\n",
        "a: &b 1\n",
        "---\na: 1\n",
        "a: 1 # note\n",
        "a: 1\n  # note\n",
        "a: 1\n# note\n",
        "wwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwww: []\n",
        "wwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwww: |\n  x\n",
        "\"a\": 1\n",
        "'a':1\n",
        "'a' : 1\n",
        "'it''s': 1\n",
        "a: >+\n  b\n",
        "a: 'it''s'\n",
        "a漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢: []\n",
        "a: \"say \\\"a\\\"\"\n",
        "a: 'b' 'c'\n",
        "a: \"b\" # \"c\"\n",
        "a: |\n    b\n",
        "a: one\n  two\n",
        "a: 1\na: 2\n",
    ] {
        assert!(!kept(text), "{text:?}");
    }
}

#[test]
fn an_empty_collection_on_a_long_line_is_left_to_prettier() {
    let layout = DataLayout {
        width: 3,
        is_plain: true,
        single_quote: true,
    };
    assert!(!is_settled("- []\n", &layout));
    assert!(!is_settled("- {}\n", &layout));
}
