use super::*;

fn message(text: &str) -> Message<'_> {
    serde_json::from_str(text).unwrap()
}

#[test]
fn reads_messages_one_after_another_and_stops_at_the_end() {
    let text = "Content-Length: 7\r\n\r\n{\"a\":1}content-length: 2\r\nOther: x\r\n\r\n[]";
    let mut input = std::io::Cursor::new(text.as_bytes().to_vec());
    assert_eq!(read_frame(&mut input).unwrap().unwrap(), b"{\"a\":1}");
    assert_eq!(read_frame(&mut input).unwrap().unwrap(), b"[]");
    assert!(read_frame(&mut input).unwrap().is_none());
    let mut headless = std::io::Cursor::new(b"X: 1\r\n\r\n{}".to_vec());
    assert!(read_frame(&mut headless).is_err());
}

#[test]
fn hands_on_results_as_written_binary_ones_decoded_and_errors_as_text() {
    assert_eq!(reply(&message(r#"{"id":1,"result":{"a": [1, 2]}}"#), false).unwrap(), br#"{"a": [1, 2]}"#);
    assert_eq!(reply(&message(r#"{"id":1,"result":null}"#), false).unwrap(), b"");
    assert_eq!(reply(&message(r#"{"id":1,"result":{"data":"aGk="}}"#), true).unwrap(), b"hi");
    assert_eq!(reply(&message(r#"{"id":1,"error":{"code":1,"message":"no project"}}"#), false), Err("no project".to_string()));
}

fn installed_compiler() -> Option<std::path::PathBuf> {
    std::env::var_os("NITPICKER_TYPESCRIPT_COMPILER").map(std::path::PathBuf::from).filter(|path| path.is_file())
}

#[test]
fn answers_questions_of_several_threads_on_one_compiler() {
    let Some(compiler) = installed_compiler() else { return };
    let shared = Shared::start(&compiler, &std::env::temp_dir(), None).unwrap();
    let ask = |method: &str, payload: &[u8]| shared.ask(method, &[payload]).unwrap().remove(0).recv().unwrap();
    assert!(ask("initialize", b"null").is_ok());
    let answers: Vec<Reply> = std::thread::scope(|scope| {
        let asked: Vec<_> = (0..4).map(|_| scope.spawn(|| ask("release", br#"{"snapshot": 999}"#))).collect();
        asked.into_iter().map(|thread| thread.join().unwrap()).collect()
    });
    assert!(answers.iter().all(Result::is_err), "{answers:?}");
    assert!(shared.is_open());
}

#[cfg(unix)]
fn scripted_compiler(name: &str, script: &str, limit: Duration) -> (std::path::PathBuf, Arc<Shared>) {
    use std::os::unix::fs::PermissionsExt;
    let folder = std::env::temp_dir().join(format!("nitpicker-{name}-compiler-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let compiler = folder.join("compiler");
    std::fs::write(&compiler, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(&compiler, std::fs::Permissions::from_mode(0o755)).unwrap();
    loop {
        match Shared::start_within(limit, &compiler, &folder, None) {
            Ok(shared) => return (folder, shared),
            Err(error) if error.kind() == std::io::ErrorKind::ExecutableFileBusy => std::thread::sleep(Duration::from_millis(10)),
            Err(error) => panic!("{error}"),
        }
    }
}

#[cfg(unix)]
#[test]
fn waits_on_while_a_compiler_answers_other_questions() {
    let frame = |body: &str| format!("printf 'Content-Length: {}\\r\\n\\r\\n{body}'", body.len());
    let busy = frame(r#"{"id":9}"#);
    let answer = frame(r#"{"id":1,"result":1}"#);
    let script = format!("for beat in 1 2 3 4 5 6 7 8 9 10; do sleep 0.2; {busy}; done\n{answer}\nexec sleep 30");
    let (folder, shared) = scripted_compiler("busy", &script, Duration::from_millis(1500));
    let asked = shared.ask("initialize", &[b"null"]).unwrap().remove(0);
    assert_eq!(shared.wait(&asked).unwrap(), Ok(b"1".to_vec()));
    std::fs::remove_dir_all(folder).unwrap();
}

#[cfg(unix)]
#[test]
fn stops_a_compiler_that_stays_silent_and_says_why() {
    let (folder, shared) = scripted_compiler("silent", "exec sleep 30", Duration::from_millis(200));
    let asked = shared.ask("initialize", &[b"null"]).unwrap().remove(0);
    let error = shared.wait(&asked).unwrap_err();
    assert_eq!(error.to_string(), "the compiler has not answered for 0.2 seconds");
    assert!(asked.recv_timeout(Duration::from_secs(10)).unwrap().is_err());
    assert!(!shared.is_open());
    std::fs::remove_dir_all(folder).unwrap();
}
