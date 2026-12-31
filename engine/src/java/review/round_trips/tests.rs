use super::called::tested;

const PAIR: [(&str, &str); 1] = [("encode", "decode")];

fn is_tested(text: &str) -> bool {
    tested(&PAIR, &[text])[0]
}

#[test]
fn follows_a_helper_held_in_a_field_and_skips_a_method_without_a_body() {
    let with = |helper: &str| {
        is_tested(&format!(
            "class CodecTest {{ {helper} abstract void later(); @Test void roundTrips() {{ prepare.run(decode()); }} }}"
        ))
    };
    assert!(with("private Runnable prepare = () -> { encode(); };"));
    assert!(!with("private Runnable prepare = encode();"));
}

#[test]
fn wants_one_test_that_calls_both() {
    assert!(!is_tested(
        "class T { @Test void a() { encode(1); } @Test void b() { decode(1); } }"
    ));
    assert!(!is_tested("class T { void a() { decode(encode(1)); } }"));
    assert!(is_tested(
        "class T { @Nested class N { @Test void a() { b(); } } \
         void b() { c(); encode(1); } void c() { b(); decode(1); } }"
    ));
}

#[test]
fn marks_each_pair_on_its_own() {
    let pairs = [("encode", "decode"), ("pack", "unpack"), ("load", "dump")];
    let tests = [
        "class A { @Test void a() { unpack(pack(1)); load(); } }",
        "class B { @Test void a() { decode(encode(1)); dump(); } }",
    ];
    assert_eq!(tested(&pairs, &tests), [true, true, false]);
}
