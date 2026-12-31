//! The engine asks one session of the linked compiler from several threads. Loading a project and releasing another one
//! that extends the same chain of tsconfig files must not fail.
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use tsrs_api::{Handler, Response, Session, SessionOptions};

const ROUNDS: usize = 400;

fn written(root: &Path, file: &str, text: &str) {
    let path = root.join(file);
    fs::create_dir_all(path.parent().expect("parent")).expect("folder");
    fs::write(path, text).expect("file");
}

fn asked(session: &Session, method: &str, parameters: &Value) -> Result<Value, String> {
    let answer = session
        .handle_request(method, parameters.to_string().as_bytes())
        .map_err(|error| error.to_string())?;
    match answer {
        Response::Json(text) if !text.is_empty() => serde_json::from_str(&text).map_err(|error| error.to_string()),
        _ => Ok(Value::Null),
    }
}

fn loaded_and_released(session: &Session, tsconfig: &str) {
    for round in 0..ROUNDS {
        let created = asked(session, "createSnapshot", &json!({ "openProjects": [tsconfig] }))
            .unwrap_or_else(|error| panic!("round {round} of {tsconfig}: {error}"));
        asked(session, "release", &json!({ "snapshot": created["snapshot"] })).expect("released");
    }
}

#[test]
fn projects_that_extend_one_chain_load_side_by_side() {
    let root = std::env::temp_dir().join(format!("nitpicker-sessions-{}", std::process::id()));
    written(&root, "base.json", r#"{ "compilerOptions": { "noLib": true } }"#);
    written(&root, "middle.json", r#"{ "extends": "./base.json" }"#);
    for project in ["one", "two"] {
        written(
            &root,
            &format!("{project}/tsconfig.json"),
            r#"{ "extends": "../middle.json" }"#,
        );
        written(&root, &format!("{project}/main.ts"), "export const value = 1;\n");
    }
    let folder = root.to_str().expect("unicode").replace('\\', "/");
    let options = SessionOptions::new(folder.clone(), folder.clone(), Arc::new(tsrs_vfs::osvfs::fs()), true);
    let session = Session::new(options);
    std::thread::scope(|scope| {
        for project in ["one", "two"] {
            let (session, tsconfig) = (&session, format!("{folder}/{project}/tsconfig.json"));
            scope.spawn(move || loaded_and_released(session, &tsconfig));
        }
    });
    session.close();
    fs::remove_dir_all(root).expect("removed");
}
