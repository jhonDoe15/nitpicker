use super::*;
use serde_json::json;

fn source(name: &str, text: &str) -> String {
    let folder = std::env::temp_dir().join(format!("nitpicker-global-types-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join(name);
    std::fs::write(&file, text).unwrap();
    file.to_str().unwrap().to_string()
}

#[test]
fn old_missing_or_replaced_libraries_ask() {
    for options in [
        json!({ "noLib": true }),
        json!({ "libReplacement": true }),
        json!({ "target": 4 }),
        json!({ "target": 11, "lib": ["lib.es2017.d.ts", "lib.es2018.asynciterable.d.ts"] }),
        json!({ "lib": [] }),
    ] {
        assert!(needed(&options, &[]), "{options}");
    }
}

#[test]
fn full_libraries_with_no_using_declaration_do_not_ask() {
    let plain = source("plain.ts", "// written using the helper\nexport const using = 1;\n");
    let declared = source("types.d.ts", "using a: any;\n");
    for options in [
        json!({}),
        json!({ "target": 5 }),
        json!({ "target": 2, "lib": ["lib.dom.d.ts", "lib.es2024.d.ts"] }),
        json!({ "lib": ["/libs/lib.es2018.full.d.ts"] }),
    ] {
        let files = [
            plain.clone(),
            declared.clone(),
            "bundled:///libs/lib.es5.d.ts".to_string(),
        ];
        assert!(!needed(&options, &files), "{options}");
    }
}

#[test]
fn a_using_declaration_asks_unless_the_libraries_have_the_disposable_types() {
    let forms = [
        "using a = open();",
        "async function f() { await using a: Disposable = open(); }",
        "{ using a /* c */ = open(); }",
        "{ using a // c\n = open(); }",
        "{ using \\u0061 = open(); }",
        "{ using a, b = open(); }",
        "{ using\u{feff}a = open(); }",
        "for (using a of all()) {}",
        "{ using a!: any = open(); }",
    ];
    for (index, form) in forms.iter().enumerate() {
        let file = source(&format!("using-{index}.ts"), form);
        assert!(
            needed(&json!({ "lib": ["lib.es2024.d.ts"] }), std::slice::from_ref(&file)),
            "{form}"
        );
        assert!(needed(&json!({ "target": 11 }), std::slice::from_ref(&file)), "{form}");
        for options in [
            json!({ "lib": ["lib.es2024.d.ts", "lib.esnext.disposable.d.ts"] }),
            json!({ "lib": ["lib.esnext.d.ts"] }),
            json!({ "target": 99 }),
        ] {
            assert!(!needed(&options, std::slice::from_ref(&file)), "{form} {options}");
        }
    }
}

#[test]
fn a_source_that_cannot_be_read_asks() {
    assert!(needed(&json!({}), &["/nonexistent/nitpicker/a.ts".to_string()]));
}

#[test]
fn a_using_declaration_is_found_in_utf16_and_javascript() {
    let options = json!({ "lib": ["lib.es2024.d.ts"] });
    let units = "{ using a = b(); }".encode_utf16().flat_map(u16::to_le_bytes);
    let wide: Vec<u8> = [0xff, 0xfe].into_iter().chain(units).collect();
    let file = source("wide.ts", "");
    std::fs::write(&file, wide).unwrap();
    assert!(needed(&options, &[file]));
    assert!(needed(
        &options,
        &[source("typed.js", "{ using a /** @type {any} */ = null; }")]
    ));
}
