use super::UnbufferedFileIo;
use crate::engine::FileRule;
use crate::rust::rules::marked::{check, check_silent};
use crate::rust::rules::per_item::tests::messages;

const DEPENDENCIES: &str = "bincode = \"1\"\nbyteorder = \"1\"\nciborium = \"0.2\"\ncsv = \"1\"\nflate2 = \
    \"1\"\nfs-err = \"3\"\nrmp-serde = \"1\"\nserde_json = \"1\"\nserde_yaml = \"0.9\"\ntempfile = \"3\"\ntokio \
    = \"1\"\ncrossbeam-channel = \"0.5\"\ncrossterm = \"0.28\"\nreqwest = \"0.12\"\n";

fn rule() -> Box<dyn FileRule> {
    Box::new(UnbufferedFileIo::default())
}

#[test]
fn reports_small_writes_straight_to_a_file() {
    check(rule, DEPENDENCIES, "files-writes", include_str!("cases/writes.txt"));
}

#[test]
fn reports_small_reads_and_formats_that_work_byte_by_byte() {
    check(rule, DEPENDENCIES, "files-formats", include_str!("cases/formats.txt"));
}

#[test]
fn leaves_files_that_are_buffered_or_moved_in_large_blocks() {
    check_silent(
        rule,
        DEPENDENCIES,
        "files-silent-writes",
        include_str!("cases/silent_writes.txt"),
    );
    check_silent(
        rule,
        DEPENDENCIES,
        "files-silent-reads",
        include_str!("cases/silent_reads.txt"),
    );
}

#[test]
fn tells_right_from_wrong_in_larger_files() {
    check(
        rule,
        DEPENDENCIES,
        "files-realistic",
        include_str!("cases/realistic.txt"),
    );
}

#[test]
fn holds_for_what_a_review_found() {
    check(rule, DEPENDENCIES, "files-review", include_str!("cases/review.txt"));
}

/// A generated syntax tree: every method hands a field that is no file to a call. It took minutes.
#[test]
fn a_large_file_whose_fields_are_no_files_is_quick() {
    let node = |at: usize| {
        format!(
            "pub struct Node{at} {{ syntax: SyntaxNode }}\nimpl Node{at} {{\n    fn cast(syntax: SyntaxNode) -> \
             Option<Self> {{ \
             can(&syntax).then(|| Node{at} {{ syntax: syntax }}) }}\n    fn write_token(&self) -> Option<Token> {{ \
             support::token(&self.syntax, KIND) }}\n    fn name(&self) -> Option<Name> {{ support::child(&self.syntax) \
             }}\n}}\n"
        )
    };
    let source = format!("use std::io::Write;\n{}", (0..375).map(node).collect::<String>());
    let started = std::time::Instant::now();
    assert!(message("large", &source).is_empty());
    assert!(
        started.elapsed() < std::time::Duration::from_secs(15),
        "{:?}",
        started.elapsed()
    );
}

fn message(name: &str, source: &str) -> Vec<String> {
    messages(
        &UnbufferedFileIo::default(),
        name,
        DEPENDENCIES,
        &[("src/a.rs", source)],
    )
}

#[test]
fn a_write_message_names_the_call_and_asks_for_a_flush() {
    let source = "
fn save(path: &str, rows: &[Row]) -> std::io::Result<()> {
    let mut out = std::fs::File::create(path)?;
    for row in rows {
        writeln!(out, \"{}\", row.name)?;
    }
    Ok(())
}
";
    let expected = "`writeln!` writes to the file `out` without a buffer, so every pass of the loop is at least \
        one system call. Wrap the file in `std::io::BufWriter::new(..)` and call `flush()?` after the last \
        write.";
    assert_eq!(message("message-write", source), vec![expected.to_string()]);
}

#[test]
fn an_async_message_names_the_tokio_writer() {
    let source = "
async fn save(path: &str, rows: &[Row]) -> std::io::Result<()> {
    let mut out = tokio::fs::File::create(path).await?;
    for row in rows {
        out.write_all(format!(\"{}\\n\", row.name).as_bytes()).await?;
    }
    out.flush().await
}
";
    let expected = "`write_all` writes to the file `out` without a buffer, so every pass of the loop hands a \
        few bytes to the blocking pool. Wrap the file in `tokio::io::BufWriter::new(..)` and call \
        `flush().await?` after the last write.";
    assert_eq!(message("message-async", source), vec![expected.to_string()]);
}

#[test]
fn a_format_message_says_what_the_library_does() {
    let write = "fn save(path: &str, rows: &[Row]) -> R { serde_json::to_writer(File::create(path)?, rows)?; Ok(()) }";
    let read = "fn load(path: &str) -> R { Ok(serde_json::from_reader(File::open(path)?)?) }";
    let import = "use std::fs::File;\n";
    let writes = "`serde_json::to_writer` writes every token on its own, and this file has no buffer, so each \
        is a system call. Wrap the file in `let mut out = std::io::BufWriter::new(..)`, pass `&mut out` and call \
        `out.flush()?` after it.";
    let reads = "`serde_json::from_reader` reads a few bytes at a time, and this file has no buffer, so each \
        read is a system call. Wrap the file in `std::io::BufReader::new(..)`, or read it whole with \
        `std::fs::read` first.";
    assert_eq!(
        message("message-to", &format!("{import}{write}")),
        vec![writes.to_string()]
    );
    assert_eq!(
        message("message-from", &format!("{import}{read}")),
        vec![reads.to_string()]
    );
}

#[test]
fn a_file_handed_on_is_reported_with_the_function_that_writes() {
    let source = "
use std::io::Write;
fn write_rows(out: &mut impl Write, rows: &[Row]) -> std::io::Result<()> {
    for row in rows {
        writeln!(out, \"{}\", row.name)?;
    }
    Ok(())
}
fn save(path: &str, rows: &[Row]) -> std::io::Result<()> {
    let mut file = std::fs::File::create(path)?;
    write_rows(&mut file, rows)
}
";
    let expected = "`write_rows` writes to the file `file` in small pieces without a buffer, so each is a system call. \
        Wrap the file in `std::io::BufWriter::new(..)` and call `flush()?` after the last write.";
    assert_eq!(message("message-helper", source), vec![expected.to_string()]);
}

#[test]
fn thousands_of_loops_that_write_a_file_are_read_in_proportion_to_their_number() {
    let pass = "for row in rows { writeln!(file, \"{row}\")?; }\n";
    let library = format!(
        "use std::fs::File;\nuse std::io::Write;\npub fn f(rows: &[String]) -> std::io::Result<()> {{\nlet mut file = File::create(\"a\")?;\n{}Ok(())\n}}\n",
        pass.repeat(2_000)
    );
    let started = std::time::Instant::now();

    let found = message("long", &library);

    assert_eq!(found.len(), 1);
    let taken = started.elapsed();
    assert!(taken < std::time::Duration::from_secs(20), "took {taken:?}");
}
