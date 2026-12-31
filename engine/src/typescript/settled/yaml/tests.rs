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
        "a: word word word word word word word word\n",
        "a: >\n  b\n",
        "a: |\n    b\n",
        "a: one\n  two\n",
        "a: 1\na: 2\n",
    ] {
        assert!(!kept(text), "{text:?}");
    }
}
