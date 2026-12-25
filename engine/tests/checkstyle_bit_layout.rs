//! MagicNumber in bit packing (#4158): shifts by whole bytes and whole-byte hex masks are the layout itself. Other
//! shift counts, masks and literals are still reported.
use std::process::Command;

const SOURCE: &str = r#"package e;

class T {
  String f(int ip, long v, byte[] b) {
    String d = ((ip >>> 24) & 0xFF) + "." + ((ip >> 16) & 0xff) + "." + (ip & 0xFF);
    v = (v << 56) | (b[0] & 0xFFL) | (0xFF00 & v) | (v & 0x00FF_0000) | (b[1] & 0x7F) | 0x80;
    ip = (ip << 7) | (ip & 0x3F) | (ip ^ 0xFF) + (ip & 4096) + (ip << 12) + (ip + 8);
    ip = 16 << ip;
    if (ip == 0xFF) {
      wait(5000);
    }
    v = (ip) << 8 | (v & (0xFF)) | (v >> (8));
    return d + (v & 0xF0);
  }
}
"#;

#[test]
fn byte_shifts_and_byte_masks_are_not_magic() {
    let dir = std::env::temp_dir().join(format!("nitpicker-bit-layout-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("e")).expect("dir");
    std::fs::write(dir.join("e/T.java"), SOURCE).expect("write");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "Checkstyle", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let text = std::fs::read_to_string(&out).expect("report");
    let report: serde_json::Value = serde_json::from_str(&text).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let found: Vec<(u64, &str)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| {
            finding["rule"]
                .as_str()
                .is_some_and(|rule| rule.contains("MagicNumber"))
        })
        .map(|finding| {
            let literal = finding["message"]
                .as_str()
                .and_then(|message| message.split('\'').nth(1));
            (finding["line"].as_u64().expect("line"), literal.expect("literal"))
        })
        .collect();
    let expected = [
        (7, "7"),
        (7, "0x3F"),
        (7, "0xFF"),
        (7, "4096"),
        (7, "12"),
        (7, "8"),
        (8, "16"),
    ];
    assert_eq!(
        found,
        [&expected[..], &[(9, "0xFF"), (10, "5000"), (12, "8"), (13, "0xF0")]].concat()
    );
}
