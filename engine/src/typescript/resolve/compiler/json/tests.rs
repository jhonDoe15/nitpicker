use super::{Json, package, read};

fn text(value: &str) -> Json {
    Json::Text(value.to_string())
}

fn object(entries: &[(&str, Json)]) -> Json {
    Json::Object(
        entries
            .iter()
            .map(|(key, value)| ((*key).to_string(), value.clone()))
            .collect(),
    )
}

/// What `parseConfigFileTextToJson` of TypeScript 6.0.3 keeps of each text.
#[test]
fn a_config_is_read_as_the_compiler_reads_it() {
    let base = || ("baseUrl", text("./lib"));
    let paths = || ("paths", object(&[]));
    for (written, expected) in [
        ("", object(&[])),
        (
            r#"{"baseUrl": "./lib", "paths": {}, "baseUrl": 1}"#,
            object(&[("baseUrl", Json::Number(1.0)), paths()]),
        ),
        (
            "{\n  // options\n  \"baseUrl\": \"./lib\", /* note */\n  \"paths\": {},\n}",
            object(&[base(), paths()]),
        ),
        (r#"{"baseUrl": "./lib" "paths": {}}"#, object(&[base(), paths()])),
        (r#"{"baseUrl": "./lib", "paths": {"#, object(&[base(), paths()])),
        (
            r#"{"baseUrl": function() {}, "paths": {}}"#,
            object(&[("baseUrl", Json::Null), paths()]),
        ),
        (
            r#"{"baseUrl": "./lib" => 1, "paths": {}}"#,
            object(&[base(), ("1", Json::Null), paths()]),
        ),
        (r#"{b\u0061seUrl: './lib'}"#, object(&[base()])),
        (r#"[1, {"baseUrl": "./lib"}]"#, object(&[base()])),
        (r#"{"files": []}"#, object(&[("files", Json::List(Vec::new()))])),
    ] {
        assert_eq!(read(written).value, expected, "{written}");
    }
}

#[test]
fn only_a_syntax_error_makes_a_config_broken() {
    for (written, expected) in [
        (r#"{"a": 1}"#, false),
        ("{\"a\": 1, /* note */}", false),
        ("{'a': undefined}", false),
        (r#"{"a": 1 "b": 2}"#, true),
        (r#"{"a": 1"#, true),
    ] {
        assert_eq!(read(written).broken, expected, "{written}");
    }
}

#[test]
fn a_manifest_with_an_error_counts_as_empty() {
    assert_eq!(package(r#"{"name": "a"}"#), object(&[("name", text("a"))]));
    assert_eq!(package(r#"{"name": "a" "main": "b"}"#), object(&[]));
    assert_eq!(package(""), object(&[]));
}
