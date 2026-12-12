use super::read;

#[test]
fn values_that_are_not_json_make_the_read_unsure() {
    for text in [
        r#"{"baseUrl": function() {}, "paths": {}}"#,
        r#"{"baseUrl": class {}, "paths": {}}"#,
        r#"{"baseUrl": "./lib" => 1, "paths": {}}"#,
        r#"{"baseUrl": "./lib" ! "paths"}"#,
        r#"{"baseUrl": /, "paths": {}}"#,
        r#"{. "baseUrl": "./lib"}"#,
        r#"{"extends": "./base.json"[}"#,
        r#"{[1]: 2}"#,
        r#"{baseUrl}"#,
        r#"{1n "baseUrl": "./lib"}"#,
        r#"{b\u0061seUrl: "./lib"}"#,
    ] {
        assert!(read(text).unsure, "{text}");
    }
}

#[test]
fn comments_trailing_commas_and_missing_commas_are_read_as_the_compiler_reads_them() {
    for text in [
        "{\n  // options\n  \"baseUrl\": \"./lib\", /* note */\n  \"paths\": {\"q\": [\"x/a\",],},\n}",
        r#"{"baseUrl": "./lib" "paths": {}}"#,
        r#"{"baseUrl": "./lib", "paths": {"#,
        "",
    ] {
        assert!(!read(text).unsure, "{text}");
    }
}
