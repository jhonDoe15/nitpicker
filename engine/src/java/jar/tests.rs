use super::Jar;
use std::io::Write;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

fn written(case: &str, prefix: &[u8]) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-jar-{}-{case}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("folder");
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, options) in [("a/Stored.class", stored), ("a/Deflated.class", deflated)] {
        zip.start_file(name, options).expect("starts");
        zip.write_all(name.repeat(40).as_bytes()).expect("writes");
    }
    let bytes = zip.finish().expect("finishes").into_inner();
    let path = folder.join("some.jar");
    std::fs::write(&path, [prefix, &bytes].concat()).expect("saves");
    path
}

#[test]
fn entries_are_read_back_by_name_and_position() {
    for (case, prefix) in [("plain", &b""[..]), ("prefixed", b"#!/bin/sh\n")] {
        let jar = Jar::open(&written(case, prefix)).expect("opens");
        assert_eq!(jar.names().collect::<Vec<_>>(), ["a/Stored.class", "a/Deflated.class"]);
        for (at, name) in ["a/Stored.class", "a/Deflated.class"].into_iter().enumerate() {
            let whole = name.repeat(40).into_bytes();
            assert_eq!(jar.size(name), Some(whole.len() as u64));
            assert_eq!(jar.read_at(at), Some(whole));
        }
        assert_eq!(jar.read("a/Missing.class"), None);
    }
}

#[test]
fn an_unchanged_file_is_listed_once() {
    let path = written("shared", b"");
    let first = Jar::open(&path).expect("opens");
    let second = Jar::open(&path).expect("opens");
    assert!(std::sync::Arc::ptr_eq(&first, &second));
}

#[test]
fn damaged_bytes_are_not_returned() {
    let path = written("damaged", b"");
    let mut bytes = std::fs::read(&path).expect("reads");
    let start = 30 + "a/Stored.class".len();
    bytes[start] ^= 1;
    std::fs::write(&path, bytes).expect("saves");
    assert_eq!(Jar::open(&path).expect("opens").read("a/Stored.class"), None);
}

#[test]
fn a_changed_file_is_listed_again() {
    let path = written("changed", b"");
    let first = Jar::open(&path).expect("opens");
    written("changed", b"#!/bin/sh\n");
    let second = Jar::open(&path).expect("opens");
    assert!(!std::sync::Arc::ptr_eq(&first, &second));
    assert_eq!(
        second.read("a/Stored.class"),
        Some("a/Stored.class".repeat(40).into_bytes())
    );
}

#[test]
fn an_entry_longer_than_it_declares_is_not_returned() {
    let path = written("understated", b"");
    let mut bytes = std::fs::read(&path).expect("reads");
    let length = ("a/Deflated.class".len() * 40) as u32;
    let declared = bytes
        .windows(4)
        .enumerate()
        .filter(|(_, found)| *found == length.to_le_bytes())
        .map(|(at, _)| at)
        .next_back()
        .expect("the central directory states the size");
    bytes[declared..declared + 4].copy_from_slice(&1_u32.to_le_bytes());
    std::fs::write(&path, bytes).expect("saves");
    assert_eq!(Jar::open(&path).expect("opens").read("a/Deflated.class"), None);
}
