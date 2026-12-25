use super::parse;

fn read(source: &str) -> String {
    parse(source).map_or("refused".to_string(), |value| value.to_string())
}

#[test]
fn reads_workflows_like_the_yaml_package() {
    let workflow = concat!(
        "on:\n  push:\n    branches: [main, \"rel/*\"]\njobs:\n  t:\n    steps:\n",
        "      - uses: a@v1\n        with: { path: x }\n      - run: |\n          npm ci\n          npm test\n"
    );
    assert_eq!(
        read(workflow),
        concat!(
            r#"{"on":{"push":{"branches":["main","rel/*"]}},"jobs":{"t":{"steps":"#,
            r#"[{"uses":"a@v1","with":{"path":"x"}},{"run":"npm ci\nnpm test\n"}]}}}"#
        )
    );
    assert_eq!(
        read("- - a\n  - b\n- c: d\n  e: f\n"),
        r#"[["a","b"],{"c":"d","e":"f"}]"#
    );
    assert_eq!(read("needs:\n  [\n    a,\n    b,\n  ]\n"), r#"{"needs":["a","b"]}"#);
}

#[test]
fn folds_plain_and_block_scalars_and_resolves_the_core_schema() {
    assert_eq!(
        read("if: a ==\n  b &&\n\n  c # end\nn: 3.10\nb: TRUE\nz: ~\n"),
        r#"{"if":"a == b &&\nc","n":3.1,"b":true,"z":null}"#
    );
    assert_eq!(
        read("f: >-\n  one\n  two\n\n  three\n    four\n"),
        r#"{"f":"one two\nthree\n  four"}"#
    );
    assert_eq!(read("2: b\n1: a\nx: c\n"), "refused");
    assert_eq!(read("\"2\": b\n\"1\": a\nx: c\n"), r#"{"1":"a","2":"b","x":"c"}"#);
    assert_eq!(read("# only a comment\n"), "null");
}

#[test]
fn refuses_what_it_is_not_sure_of() {
    for source in [
        "a: 1\na: 2\n",
        "x: &a 1\n",
        "k: 0x1F\n",
        "k: 1e3\n",
        "k: |+\n  keep\n",
        "k:\tv\n",
        "a: 1\n---\nb: 2\n",
        "k: !tag v\n",
        "? complex\n: key\n",
        "k: \"open\n  quote\"\n",
        "<<: {a: 1}\n",
        "k: 12345678901234567890\n",
    ] {
        assert_eq!(read(source), "refused", "{source:?}");
    }
}
