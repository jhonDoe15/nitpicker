use super::UnflushedWriter;
use crate::rust::rules::lines;

pub(super) const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/rust/async-io/src/lib.rs");

fn writer(init: &str, end: &str) -> Vec<usize> {
    let text = format!(r#"
use tokio::io::{{BufWriter as Buffer, copy_buf}};
async fn save() {{
    let mut out = {init};
    out.write_all(b"hello").await?;
    {end}
}}"#);
    lines(&UnflushedWriter, PATH, &text)
}

const BUFFER: &str = "Buffer::new(sink)";

#[test]
fn successful_exits_need_a_flush_after_the_last_write() {
    for end in [
        "Ok(())",
        "drop(out);",
        "out = Buffer::new(other); out.flush().await?;",
        "std::mem::drop(out); return Err(e);",
        "return Ok(out.into_inner());",
        "if done { return Ok(()); } out.flush().await?;",
        "if done { out.flush().await?; }",
        "out.flush();",
        "out.flush().await?; out.write_u16(42).await?;",
        "match x { A => out.flush().await?, B => {} }",
        "{ let mut out = other; out.flush().await?; }",
    ] {
        assert_eq!(writer(BUFFER, end), [4], "{end}");
    }
}

#[test]
fn recognizes_writer_constructors_by_crate_path() {
    for init in [
        "tokio::io::BufWriter::with_capacity(64, sink)",
        "tokio::fs::File::create(path).await?",
        "tokio::fs::File::from_std(file)",
        "async_compression::tokio::write::GzipEncoder::new(sink)",
    ] {
        assert_eq!(writer(init, "drop(out);"), [4], "{init}");
    }
    for init in ["std::io::BufWriter::new(file)", "other::BufWriter::new(file)", "new_writer()"] {
        assert_eq!(writer(init, "drop(out);"), Vec::<usize>::new(), "{init}");
    }
}

#[test]
fn accepts_flush_transfer_and_error_paths() {
    for end in [
        "out.flush().await?; drop(out);",
        "out.shutdown().await.unwrap();",
        "async { out.flush().await }.await?;",
        "copy_buf(&mut reader, &mut out).await?;",
        "tokio::io::copy(&mut source, &mut out).await?;",
        "if bad { return Err(e); } out.flush().await?;",
        "if x { out.flush().await?; } else { out.shutdown().await?; }",
        "match x { A => out.flush().await?, B => return Err(e) }",
        "check()?; out.flush().await?;",
        "Err(e)",
        "out",
        "return out;",
        "Ok(out)",
        "send(out);",
        "tokio::spawn(async move { out.flush().await.unwrap(); });",
        "Container { out }",
        "Container { writer: out }",
        "let other = out;",
    ] {
        assert_eq!(writer(BUFFER, end), Vec::<usize>::new(), "{end}");
    }
}
