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
