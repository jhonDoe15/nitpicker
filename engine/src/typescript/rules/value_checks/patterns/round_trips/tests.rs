use super::tested::TestsBeside;
use crate::typescript::lint_facts::tests::project;

const PAIR: [&str; 2] = ["encode", "decode"];

fn is_tested_by(name: &str, text: &str) -> bool {
    let app = project("{}", &[("src/codec.ts", ""), (name, text)]);
    TestsBeside::in_project(app.read(), "src/codec.ts").run_both(PAIR)
}

#[test]
fn one_test_beside_the_file_has_to_name_both() {
    for (text, expected) in [
        ("it('a', () => { decode(encode('x')); });", true),
        (
            "describe('a', () => { test.each([1])('b', (x) => codec.decode(codec.encode(x))); });",
            true,
        ),
        ("it.each`a`('b', () => { const { encode } = codec; decode(1); });", true),
        ("it('a', () => encode(1)); it('b', () => decode(1));", false),
        (
            "it('encode decode', () => { 'encode decode'; /* encode(decode) */ });",
            false,
        ),
        ("const both = () => decode(encode(1)); it('a', both);", false),
        ("describe('a', () => decode(encode(1)));", false),
        ("it('a', () => { encodeAll(); decode(1); });", false),
        ("it('a', () => { decode(encode(1)); ", false),
    ] {
        assert_eq!(is_tested_by("test/codec.test.ts", text), expected, "{text}");
    }
}

#[test]
fn only_tests_the_caller_reads_too_count() {
    const TEST: &str = "it('a', () => decode(encode('x')));";
    for (name, expected) in [
        ("src/codec.spec.ts", true),
        ("test/deep/codec.integration.test.ts", true),
        ("test/other.test.ts", false),
        ("test/codecs.test.ts", false),
        ("src/codec.helper.ts", false),
        ("test/.hidden/codec.test.ts", false),
        ("test/node_modules/a/codec.test.ts", false),
    ] {
        assert_eq!(is_tested_by(name, TEST), expected, "{name}");
    }
}

#[test]
fn a_test_of_a_repository_inside_the_project_does_not_count() {
    let test = ("test/inner/codec.test.ts", "it('a', () => decode(encode('x')));");
    let app = project("{}", &[test, ("test/inner/.git/HEAD", "")]);
    let tests = TestsBeside::in_project(app.read(), "src/codec.ts");
    assert!(!tests.run_both(PAIR));
}
