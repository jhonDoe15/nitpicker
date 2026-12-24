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
