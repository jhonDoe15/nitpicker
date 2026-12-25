//! PREDICTABLE_RANDOM where the numbers become a secret in another file. FindSecBugs 1.14.0 reports every
//! predictable generator; the hardened engine reports one only where its numbers may become a secret, and used to
//! look for that in the generator's own file only. It now also follows the methods that use the generator to their
//! callers anywhere in the run: a caller that keeps the result as a password makes the generator reported, one
//! that keeps it as a score does not.
use std::process::Command;

const SOURCES: &[(&str, &str)] = &[
    (
        "acct/Signup.java",
        "package acct;

import kit.Letters;

public class Signup {
    public String register(String user) {
        String password = Letters.pick(12);
        return user + \":\" + password.length();
    }
}
",
    ),
    (
        "game/Board.java",
        "package game;

import kit.Dice;

public class Board {
    public int play() {
        int score = Dice.roll();
        return score * 2;
    }
}
",
    ),
    (
        "kit/Dice.java",
        "package kit;

import java.util.Random;

public class Dice {
    private static final Random FACES = new Random();

    public static int roll() {
        return FACES.nextInt(6) + 1;
    }
}
",
    ),
    (
        "kit/Letters.java",
        "package kit;

import java.util.Random;

public class Letters {
    private static final Random RNG = new Random();
    private static final String ALPHABET = \"abcdefghijklmnopqrstuvwxyz0123456789\";

    public static String pick(int length) {
        StringBuilder out = new StringBuilder();
        for (int i = 0; i < length; i++) {
            out.append(ALPHABET.charAt(RNG.nextInt(ALPHABET.length())));
        }
        return out.toString();
    }
}
",
    ),
];

fn findings(flags: &[&str]) -> Vec<String> {
    let dir = std::env::temp_dir().join(format!(
        "nitpicker-spotbugs-random-callers-{}-{}",
        flags.len(),
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, source) in SOURCES {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, source).expect("write");
    }
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--out"])
        .arg(&out)
        .args(flags)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut found: Vec<String> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"].as_str() == Some("PREDICTABLE_RANDOM"))
        .map(|finding| {
            format!(
                "{}:{}",
                finding["file"]
                    .as_str()
                    .expect("file")
                    .rsplit('/')
                    .next()
                    .expect("name"),
                finding["line"]
            )
        })
        .collect();
    found.sort();
    found
}

/// What SpotBugs 4.9.8 with FindSecBugs 1.14.0 reports on the same sources, compiled.
#[test]
fn exact_run_reports_every_generator() {
    assert_eq!(findings(&["--spotbugs-exact"]), ["Dice.java:6", "Letters.java:6"]);
}

/// Letters.pick's result is kept as a password in Signup; Dice.roll's as a score in Board.
#[test]
fn hardened_run_follows_the_numbers_to_callers_in_other_files() {
    assert_eq!(findings(&[]), ["Letters.java:6"]);
}
