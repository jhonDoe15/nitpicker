use super::named::is_production;
use crate::typescript::lint_facts::tests::project;

#[test]
fn a_path_into_a_source_root_is_production_code_unless_it_is_test_support() {
    let app = project(
        r#"{"layout":{"sourceRoots":["src","lib/core"],"testRoots":["test"]}}"#,
        &[],
    )
    .read();
    let file = app.path_of("test/orders/total.test.ts");
    for source in [
        "../../src/total",
        "../../src/total.ts",
        "../../src/total.test.ts",
        "../../lib/core/total",
        "@shop/app/src/total.ts",
        "src/total.ts",
    ] {
        assert!(is_production(&app, &file, source), "{source}");
    }
    for source in [
        "../helpers",
        "./orders",
        "../../src/__tests__/helpers",
        "../../src/fixtures/order",
        "../../other/total",
        "src/total",
        "src/total.test.ts",
        "@shop/total",
        "vitest",
        "",
    ] {
        assert!(!is_production(&app, &file, source), "{source}");
    }
}

#[test]
fn the_whole_project_as_source_root_leaves_out_its_test_roots() {
    let app = project(r#"{"layout":{"sourceRoots":["."],"testRoots":["test"]}}"#, &[]).read();
    let file = app.path_of("test/total.test.ts");
    assert!(is_production(&app, &file, "../total"));
    assert!(!is_production(&app, &file, "./helpers"));
    assert!(!is_production(&app, &file, "../../elsewhere/total"));
}
