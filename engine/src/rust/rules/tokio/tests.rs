use super::select::CancelUnsafeSelect;
use super::unflushed::UnflushedAsyncWriter;
use crate::engine::FileRule;
use crate::rust::rules::per_item::tests::run;

const NONE: Vec<usize> = Vec::new();

fn lines(rule: &dyn FileRule, name: &str, source: &str) -> Vec<usize> {
    let sources = [("src/lib.rs", "mod a;\n"), ("src/a.rs", source)];
    run(rule, name, "tokio = \"1\"\nbase = \"1\"\n", &sources).into_iter().map(|(_, line)| line).collect()
}

const WRITER: &str = "use tokio::fs::{File, OpenOptions};\nuse tokio::io::{AsyncWriteExt, BufWriter};\n";

fn unflushed(name: &str, body: &str) -> Vec<usize> {
    lines(&UnflushedAsyncWriter, name, &format!("{WRITER}{body}"))
}

#[test]
fn reports_a_writer_dropped_after_its_last_write() {
    let source = "async fn created(path: &Path) -> Result<()> {
    let mut file = File::create(path).await.context(\"open\")?;
    file.write_all(b\"a\").await?;
    file.metadata().await?;
    Ok(())
}
async fn opened(path: &Path) -> Result<()> {
    let mut file = OpenOptions::new().append(true).open(path).await?;
    for line in LINES {
        file.write_all(line).await?;
    }
    drop(file);
    read(path).await
}
async fn buffered(file: File) -> Result<()> {
    let mut out = BufWriter::new(file);
    out.flush().await?;
    out.write_u32(7).await?;
    Ok(())
}
async fn matched(path: &Path) -> Result<()> {
    let mut file = match File::create(path).await { Ok(file) => file, Err(error) => return Err(error) };
    for _ in LINES { file.flush().await?; }
    file.write_all(b\"a\").await
}
async fn unwrapped(file: File) -> Result<()> {
    let mut out = BufWriter::with_capacity(8, file);
    out.write_all(b\"a\").await?;
    out.into_inner().sync_all().await
}
";
    assert_eq!(unflushed("reported", source), vec![5, 12, 20, 26, 30]);
    let renamed = "async fn f() { let mut a = base::tokio::fs::File::create(P).await?; a.write_all(B).await?; }\n";
    assert_eq!(unflushed("renamed", renamed), vec![3]);
}

#[test]
fn accepts_a_writer_that_is_finished_or_handed_on() {
    let open = "async fn f(path: &Path) -> Result<T> { let mut file = File::create(path).await?; ";
    let quiet = [
        "file.write_all(B).await?; file.flush().await?; Ok(()) }",
        "file.write_all(B).await?; file.sync_all().await?; Ok(()) }",
        "file.write_all(B).await?; tokio::io::copy(&mut from, &mut file).await?; Ok(()) }",
        "file.write_all(B).await?; let done = file.into_std().await; Ok(()) }",
        "file.write_all(B).await?; Ok(file) }",
        "file.write_all(B).await?; finish(&mut file).await }",
        "file.write_all(B).await?; Ok(Log { file }) }",
        "loop { file.write_all(next().await).await?; } }",
        "loop { file.flush().await?; if done() { break; } file.write_all(B).await?; } Ok(()) }",
        "file.read_to_end(&mut out).await?; Ok(()) }",
    ];
    for (name, body) in quiet.iter().enumerate() {
        assert_eq!(unflushed(&format!("finished-{name}"), &format!("{open}{body}\n")), NONE, "{body}");
    }
    let other = [
        "fn f() { let mut out = std::io::BufWriter::new(std::fs::File::create(P)?); out.write_all(B)?; }\n",
        "#[tokio::test]\nasync fn f() { let mut file = File::create(P).await?; file.write_all(B).await?; }\n",
    ];
    for (name, source) in other.iter().enumerate() {
        assert_eq!(unflushed(&format!("other-{name}"), source), NONE, "{source}");
    }
}

fn selected(name: &str, tick: &str, future: &str) -> Vec<usize> {
    let source = format!(
        "use tokio::select;
struct Conn {{ stream: TcpStream }}
impl Conn {{
    async fn frame(&mut self) -> u32 {{ self.length().await }}
    async fn length(&mut self) -> u32 {{ self.stream.read_u32().await }}
    async fn tag(&mut self) -> u8 {{ self.stream.read_u8().await }}
}}
async fn message(mut reader: impl AsyncRead + Unpin) -> u32 {{ reader.read_u32_le().await }}
async fn report(url: &str, body: &[u8]) {{ let mut to = connect(url).await; to.write_all(body).await; }}
struct Mailbox {{ next: Queue }}
impl Mailbox {{ async fn read_line(&mut self, _: u8) {{ self.next.recv().await }} }}
async fn serve(conn: &mut Conn, sock: &mut TcpStream, line: &mut String, maybe: &mut Option<S>, mail: &mut Mailbox) {{
    let mut whole = pin!(sock.read_exact(&mut head));
    loop {{
        select! {{
            biased;
            _ = tick.tick() => {tick},
            read = {future} => {{ handle(read); }}
        }}
    }}
}}
"
    );
    lines(&CancelUnsafeSelect::default(), name, &source)
}

#[test]
fn reports_a_future_that_loses_data_when_another_branch_wins() {
    let futures = [
        "sock.read_exact(&mut head)",
        "sock.read_u16(), if ready",
        "sock.read_line(line)",
        "sock.write_all(&head)",
        "timeout(LIMIT, sock.read_to_string(line))",
        "conn.frame()",
        "message(&mut *sock)",
        "maybe.as_mut().unwrap().read_exact(&mut head)",
        "Pin::new(&mut *sock).read_u32()",
        "sock.read_to_end(&mut Vec::new())",
    ];
    for (name, future) in futures.iter().enumerate() {
        assert_eq!(selected(&format!("lost-{name}"), "{ beat().await; }", future), vec![18], "{future}");
    }
}

#[test]
fn accepts_a_future_that_can_be_dropped() {
    let futures = [
        "sock.read_u8()",
        "sock.read(&mut head)",
        "sock.read_until(b'\\n', line)",
        "log.read_line()",
        "&mut whole",
        "conn.tag()",
        "lock.lock()",
        "sock.read_to_end(line)",
        "report(line, &head)",
        "async { let mut to = open().await; to.write_all(line).await }",
        "mail.read_line(0)",
        "sleep(line.read_u32::<BigEndian>())",
    ];
    for (name, future) in futures.iter().enumerate() {
        assert_eq!(selected(&format!("kept-{name}"), "{ beat().await; }", future), NONE, "{future}");
    }
    let leaving = [
        "return", "break", "{ stop(); return; }", "panic!()", "anyhow::bail!(1)", "{ Err(e)? }",
        "match next { Some(_) => return, None => break }",
    ];
    for (name, tick) in leaving.iter().enumerate() {
        assert_eq!(selected(&format!("left-{name}"), tick, "sock.read_exact(&mut head)"), NONE, "{tick}");
    }
}

#[test]
fn accepts_a_select_outside_a_loop_or_of_another_crate() {
    let once = "async fn f(s: &mut S) { tokio::select! { _ = t.tick() => {} r = s.read_exact(b) => {} } }\n";
    let own = "async fn f(s: &mut S) { loop { mine::select! { _ = t.tick() => {} r = s.read_exact(b) => {} } } }\n";
    let fresh = "async fn f(b: &mut [u8]) { loop { let mut s = open().await;
tokio::select! { _ = t.tick() => {} r = s.read_exact(b) => {} } } }\n";
    let chosen = "async fn f(s: &mut S) { loop {
let n = tokio::select! { _ = t.tick() => None, r = s.read_u32() => Some(r) };
let Some(n) = n else { break }; } }\n";
    for (name, source) in [once, own, fresh, chosen].iter().enumerate() {
        assert_eq!(lines(&CancelUnsafeSelect::default(), &format!("apart-{name}"), source), NONE, "{source}");
    }
}

#[test]
fn follows_a_helper_in_another_file_and_leaves_a_name_declared_twice() {
    let reads = "pub async fn frame(from: &mut S) -> u32 { from.read_u32().await }\n";
    let races = "use crate::wire::frame;
async fn f(s: &mut S) { loop { tokio::select! { _ = t.tick() => {} r = frame(s) => {} } } }\n";
    let twice = format!("#[cfg(unix)]\n{reads}#[cfg(windows)]\n{reads}");
    let found = |name: &str, wire: &str| {
        let sources = [("src/lib.rs", "mod a;\nmod wire;\n"), ("src/a.rs", races), ("src/wire.rs", wire)];
        run(&CancelUnsafeSelect::default(), name, "tokio = \"1\"\n", &sources)
    };
    assert_eq!(found("across", reads), vec![("a.rs".to_string(), 2)]);
    assert_eq!(found("twice", &twice), Vec::new());
}
