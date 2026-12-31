use super::{Face, Feature, FeatureLayout, Role, Roles};
use serde_json::{Value, json};

fn roles(layout: &Value, face: Face) -> Roles {
    let layout = FeatureLayout::read(layout).expect("a layout");
    Roles::new(&layout, face).expect("globs that can be read")
}

fn feature(directory: &str, is_public: bool) -> Role {
    Role::Feature(Feature {
        directory: directory.to_string(),
        name: directory.rsplit('/').next().unwrap_or_default().to_string(),
        is_public,
    })
}

const BILLING: &str = "app/features/billing";

#[test]
fn a_file_belongs_to_the_folders_above_it() {
    let layout =
        json!({ "sharedRoots": ["**/shared"], "featureRoots": ["app/features"], "sharedInsideFeatures": false });
    let roles = roles(&layout, Face::Jvm);
    let cases = [
        ("app/shared/money.py", Role::Shared),
        ("app/features/billing/invoice.py", feature(BILLING, true)),
        ("app/features/readme.py", Role::Other),
        ("lib/features/billing/invoice.py", Role::Other),
        ("app/features/shared/tax.py", Role::Shared),
        ("app/features/billing/shared/tax.py", feature(BILLING, false)),
    ];
    for (file, role) in cases {
        assert_eq!(roles.of(file), role, "{file}");
    }
}

#[test]
fn shared_folders_that_the_project_names_are_shared_inside_a_feature_too() {
    let layout = json!({ "sharedRoots": ["**/shared"], "featureRoots": ["app/features"] });
    assert_eq!(
        roles(&layout, Face::Jvm).of("app/features/billing/shared/tax.py"),
        Role::Shared
    );
}

#[test]
fn a_file_belongs_to_the_innermost_feature() {
    let layout = json!({ "featureRoots": ["app/features", "app/features/billing/plugins"] });
    let roles = roles(&layout, Face::Python);
    assert_eq!(
        roles.of("app/features/billing/plugins/pdf/render.py"),
        feature("app/features/billing/plugins/pdf", true)
    );
    assert_eq!(
        roles.of("app/features/billing/plugins/__init__.py"),
        feature(BILLING, false)
    );
}

#[test]
fn a_project_can_leave_folders_out_and_join_two_into_one_feature() {
    let named = json!({ "sharedRoots": ["src/shop/shared"], "featureRoots": ["src/shop"], "notFeatures": ["service"] });
    let spring = roles(&named, Face::Jvm);
    assert_eq!(spring.of("src/shop/service/Billing.java"), Role::Other);
    assert_eq!(
        spring.of("src/shop/billing/service/Rates.java"),
        feature("src/shop/billing", false)
    );
    let joined = roles(
        &json!({
            "featureRoots": ["**/features"],
            "aliases": { "kt/features/orders": "java/features/orders" },
            "notFeatureFolders": ["kt/features/lib"],
        }),
        Face::Jvm,
    );
    let orders = "java/features/orders";
    assert_eq!(joined.of("kt/features/orders/Rules.kt"), feature(orders, true));
    assert_eq!(
        joined.of("kt/features/orders/internal/Ledger.kt"),
        feature(orders, false)
    );
    assert_eq!(joined.of("kt/features/lib/Util.kt"), Role::Other);
}

#[test]
fn each_language_has_its_own_public_files() {
    let cases = [
        (Face::Python, "__init__.py", true),
        (Face::Python, "api.py", true),
        (Face::Python, "_rates.py", false),
        (Face::Python, "internal/__init__.py", false),
        (Face::Jvm, "Invoice.java", true),
        (Face::Go, "internal/rates.go", false),
        (Face::TypeScript, "index.mts", true),
        (Face::TypeScript, "index.test.ts", false),
        (Face::TypeScript, "ui/index.ts", false),
        (Face::Rust, "mod.rs", true),
        (Face::Rust, "rates.rs", true),
        (Face::Rust, "rates/mod.rs", true),
        (Face::Rust, "src/lib.rs", true),
        (Face::Rust, "rates/daily.rs", false),
    ];
    for (face, file, is_public) in cases {
        let found = roles(&Value::Null, face).of(&format!("{BILLING}/{file}"));
        assert_eq!(found, feature(BILLING, is_public), "{face:?} {file}");
    }
}

#[test]
fn a_rust_module_stands_for_its_folder() {
    let roles = roles(&Value::Null, Face::Rust);
    assert_eq!(roles.of("app/features/billing.rs"), feature(BILLING, true));
    let billing = roles.of("app/features/billing/mod.rs");
    assert_eq!(
        billing.feature().map(|feature| roles.face_of(feature)),
        Some(format!("the root module of {BILLING} or a module directly under it"))
    );
}
