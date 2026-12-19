use super::CancelledIo;
use super::tests::PATH;
use crate::rust::rules::lines;

fn select(future: &str, other: &str) -> Vec<usize> {
    let text = format!(r#"
use tokio::select;
async fn run() {{
    let mut saved = Vec::new();
    loop {{
        let mut scratch = Vec::new();
        select! {{
            biased;
            r = {future}, if ready => handle(r?),
            _ = timer.tick() => {other},
        }}
    }}
}}"#);
    lines(&CancelledIo, PATH, &text)
}

#[test]
fn reports_each_restarted_transfer() {
    for future in [
        "sock.read_exact(&mut bytes)", "sock.read_to_end(&mut bytes)", "sock.read_to_string(&mut text)",
        "sock.read_line(&mut text)", "sock.read_until(0, &mut scratch)", "sock.write_all(&bytes)",
        "sock.write_all_buf(&mut Cursor::new(data))", "sock.read_u16()", "sock.read_i32_le()", "sock.read_f64()",
        "sock.read_u128_le()",
    ] {
        assert_eq!(select(future, "continue"), [9], "{future}");
    }
}

#[test]
fn preserves_pending_futures_progress_and_fairness_only_calls() {
    for future in [
        "&mut fut", "lock.lock()", "sem.acquire()", "notify.notified()", "sock.read(&mut bytes)",
        "sock.read_until(0, &mut saved)", "sock.write_all_buf(&mut saved)", "sock.read_u8()", "frames.next()",
    ] {
        assert_eq!(select(future, "heartbeat().await"), Vec::<usize>::new(), "{future}");
    }
}

#[test]
fn only_another_branch_that_can_repeat_matters() {
    let future = "sock.read_exact(&mut bytes)";
    for handler in ["return", "break", "{ clean(); return Ok(()); }", "if x { break } else { return }"] {
        assert_eq!(select(future, handler), Vec::<usize>::new(), "{handler}");
    }
    assert_eq!(select(future, "if x { break }"), [9]);
    assert_eq!(select(future, "send().await?"), [9]);
}

#[test]
fn skips_one_shot_selects_other_macros_and_shutdown() {
    let source = r#"
async fn run() {
    tokio::select! { _ = s.read_u32() => (), _ = tick() => () }
    loop { tokio::select! { _ = s.read_u32() => (), _ = tick() => () } break; }
    loop { return tokio::select! { _ = s.read_u32() => (), _ = tick() => () }; }
    loop {
        futures::select! { _ = s.read_u32() => (), _ = tick() => () }
        tokio::select! {
            _ = s.read_u32() => (),
            _ = token.cancelled() => stop()?,
            _ = tick(), if false => (),
            else => continue,
        }
        tokio::select! { _ = s.read_u32() => break, _ = tick() => () }
    }
}"#;
    assert_eq!(lines(&CancelledIo, PATH, source), [14]);
}
