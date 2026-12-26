//! What a finding of `undefined-client-env` says, and what it is known by when the code around it moves.
mod client_env;

use client_env::findings;
use serde_json::Value;

const VITE: &str = r#"--- package.json
{ "devDependencies": { "vite": "8.0.0" } }
--- vite.config.ts
export default {};
--- index.html
<script type="module" src="/src/main.ts"></script>
--- src/main.ts
"#;

/// The only finding of a case.
fn only(files: &str) -> Value {
    let mut found = findings(&format!("=== only\n{files}"), "only");
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

fn assert_says(finding: &Value, parts: &[&str]) {
    let message = finding["message"].as_str().expect("message");
    for part in parts {
        assert!(message.contains(part), "`{part}` is missing from: {message}");
    }
}

fn shared_by(client: &str) -> String {
    let view = "'use client';\nimport { api } from '../lib/api';\nexport const View = () => api;";
    format!("--- lib/api.ts\nexport const api = process.env.API_URL;\n--- {client}\n{view}\n")
}

#[test]
fn a_finding_is_known_by_its_variable_so_that_a_renamed_importer_makes_no_new_one() {
    let (before, after) = (only(&shared_by("app/view.tsx")), only(&shared_by("app/panel.tsx")));
    assert_eq!(before["data"]["subject"], "API_URL");
    assert_eq!(after["data"], before["data"]);
}

#[test]
fn a_read_that_two_client_modules_reach_is_one_finding_that_names_the_first() {
    let second = shared_by("app/b.tsx");
    let first = "--- app/a.tsx\n'use client';\nimport { api } from '../lib/api';\nexport const Other = () => api;\n";
    assert_says(&only(&format!("{second}{first}")), &["through `app/a.tsx`"]);
}

#[test]
fn a_finding_points_at_the_start_of_the_read() {
    let view = "export const View = () => <a href={process.env.API_URL}>api</a>;";
    let found = only(&format!("--- app/view.tsx\n'use client';\n{view}\n"));
    assert_eq!((found["line"].as_u64(), found["column"].as_u64()), (Some(2), Some(36)));
}

#[test]
fn a_module_that_throws_on_load_says_that_the_importer_breaks() {
    let lib = "--- lib/db.ts\nif (!process.env.DATABASE_URL) throw new Error('no url');\nexport const size = 20;\n";
    let view = "--- app/view.tsx\n'use client';\nimport { size } from '../lib/db';\nexport const View = () => size;\n";
    assert_says(
        &only(&format!("{lib}{view}")),
        &["`DATABASE_URL`", "throws", "`app/view.tsx`", "server"],
    );
}

#[test]
fn a_private_name_handed_to_a_helper_is_told_to_stay_on_the_server_or_to_become_public() {
    let view = "const need = (name) => process.env[name];\nexport const View = () => need('API_URL');";
    let found = only(&format!("--- app/view.tsx\n'use client';\n{view}\n"));
    assert_says(
        &found,
        &["`API_URL`", "on the server", "`process.env.NEXT_PUBLIC_API_URL`"],
    );
}

#[test]
fn a_read_of_process_in_a_vite_app_names_the_variable_that_vite_would_provide() {
    let private = only(&format!("{VITE}export const api = process.env.API_URL;\n"));
    assert_says(&private, &["`API_URL`", "Vite", "`import.meta.env.VITE_API_URL`"]);
    let public = only(&format!("{VITE}export const api = process.env.VITE_API_URL;\n"));
    assert_says(&public, &["`VITE_API_URL`", "`import.meta.env.VITE_API_URL`"]);
    let migrated = only(&format!("{VITE}export const api = process.env.REACT_APP_API_URL;\n"));
    assert_says(&migrated, &["`REACT_APP_API_URL`", "`import.meta.env.VITE_API_URL`"]);
}

#[test]
fn a_vite_app_with_a_prefix_of_its_own_is_told_that_prefix() {
    let files = VITE.replace("export default {};", "export default { envPrefix: 'SHOP_' };");
    let found = only(&format!("{files}export const api = import.meta.env.API_URL;\n"));
    assert_says(&found, &["`API_URL`", "`SHOP_API_URL`"]);
}

#[test]
fn a_create_react_app_is_told_its_prefix() {
    let manifest = "--- package.json\n{ \"dependencies\": { \"react-scripts\": \"5.0.1\" } }\n";
    let found = only(&format!(
        "{manifest}--- src/api.js\nexport const api = process.env.API_URL;\n"
    ));
    assert_says(&found, &["`API_URL`", "Create React App", "`REACT_APP_API_URL`"]);
}

#[test]
fn a_prefix_left_over_from_another_bundler_is_replaced_and_not_doubled() {
    let found = only("--- app/view.tsx\n'use client';\nexport const api = process.env.REACT_APP_API_URL;\n");
    assert_says(&found, &["`REACT_APP_API_URL`", "`NEXT_PUBLIC_API_URL`"]);
}
