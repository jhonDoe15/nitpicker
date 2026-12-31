use super::*;
use crate::typescript::types::channel::{ERROR, RESPONSE};
use crate::typescript::types::compiler;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn linked() -> Option<(PathBuf, compiler::Supported)> {
    let compiler = Path::new(env!("CARGO_MANIFEST_DIR")).join("../node_modules/@tsrs/linux-x64-gnu/tsrs");
    let supported = compiler::supported(&compiler).ok()?;
    supported.is_linked.then_some((compiler, supported))
}

#[test]
fn a_dropped_server_lets_go_of_its_program_while_others_ask_the_same_compiler() {
    let Some((compiler, supported)) = linked() else { return };
    let folder = std::env::temp_dir().join(format!("nitpicker-dropped-server-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("a.ts"), "export const first = 1;\n").unwrap();
    std::fs::write(folder.join("tsconfig.json"), r#"{"files":["a.ts"]}"#).unwrap();
    let project = folder.join("tsconfig.json").to_string_lossy().to_string();
    for is_held in [false, true] {
        let mut server = Server::start(&compiler, &supported, &folder).expect("a server");
        server.channel.leave_others();
        let opened = server.open(&project).expect("the project");
        let other = server.channel.linked_compiler().expect("the linked compiler").clone();
        let question = format!(r#"{{"snapshot":{},"project":{}}}"#, server.snapshot, opened.id);
        let kind = || other.answer("getSourceFileNames", question.as_bytes()).unwrap().0;
        let joined = is_held.then(|| Server::joining(&server.hold().expect("held"), &opened));
        assert_eq!(kind(), RESPONSE);
        drop(server);
        assert_eq!(kind(), if is_held { RESPONSE } else { ERROR });
        drop(joined);
        assert_eq!(kind(), ERROR);
    }
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn projects_whose_configs_extend_each_other_load_beside_each_other() {
    let Some((compiler, supported)) = linked() else { return };
    let folder = std::env::temp_dir().join(format!("nitpicker-circle-loads-{}", std::process::id()));
    for (name, other) in [("one", "two"), ("two", "one")] {
        std::fs::create_dir_all(folder.join(name)).unwrap();
        std::fs::write(folder.join(name).join("a.ts"), "export const first = 1;\n").unwrap();
        let config = format!(r#"{{"extends":"../{name}.json","files":["a.ts"]}}"#);
        std::fs::write(folder.join(name).join("tsconfig.json"), config).unwrap();
        let padding = " ".repeat(200_000);
        let shared = format!(r#"{{"extends":"./{other}.json",{padding}"compilerOptions":{{"noLib":true}}}}"#);
        std::fs::write(folder.join(format!("{name}.json")), shared).unwrap();
    }
    let (sender, loaded) = std::sync::mpsc::channel();
    for _ in 0..20 {
        for name in ["one", "two"] {
            let mut server = Server::start(&compiler, &supported, &folder).expect("a server");
            let (sender, project) = (sender.clone(), folder.join(name).join("tsconfig.json"));
            std::thread::spawn(move || sender.send(server.open(&project.to_string_lossy()).is_ok()));
        }
        for _ in 0..2 {
            assert_eq!(
                loaded.recv_timeout(Duration::from_secs(30)),
                Ok(true),
                "both projects load"
            );
        }
    }
    let _ = std::fs::remove_dir_all(folder);
}
