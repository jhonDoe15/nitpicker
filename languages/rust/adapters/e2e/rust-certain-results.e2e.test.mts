import { describe, expect, it } from 'vitest';
import { temporaryRootMaker, writeFiles } from '../../../../core/test-support/temporary-roots.mts';
import { loadLanguages } from '../../../../core/languages/language-table.mts';
import { analyzeRustSnapshot } from '../rust-runner.mts';
import { CRATE_FILES } from './test-support/rust-fixtures.mts';

await loadLanguages(['rust']);

const rustE2eEnabled = process.env['NITPICKER_RUST_E2E'] === '1';
const temporaryRoot = temporaryRootMaker('rust-certain-results-');
const ANSWERED = /^(?:expect_used|unwrap_used|let_underscore_must_use)$/u;

const WORDS = `use regex::Regex;
use std::fmt::Write as _;
use std::sync::LazyLock;

const WORD: &str = r"\\w+";
static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new("[a-z]+").expect("name"));
static PAIR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        "{WORD}={WORD}"
    ))
    .unwrap()
});
thread_local! {
    static KEPT: Regex = Regex::new("a+").unwrap();
}

pub fn told(text: &str) -> String {
    let mut out = String::new();
    writeln!(out, "{}", NAME.is_match(text)).unwrap();
    let known = KEPT.with(|kept| kept.is_match(text)) && PAIR.is_match(text);
    let own = Regex::new(text).unwrap();
    let first = own.find(text).expect("a word");
    writeln!(out, "{known} {}", first.as_str()).expect("text"); let _ = std::env::current_dir().unwrap();
    out
}

#[cfg(test)]
mod tests {
    use std::{env, fs, process::Command};

    #[test]
    fn saves() {
        let dir = env::temp_dir().join(format!("shop-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let _ = Command::new("git").status();
        assert!(!dir.exists());
        assert!(super::told("a=b").contains("true"));
    }
}
`;

function answered(): string[] {
  const root = temporaryRoot();
  writeFiles(root, {
    ...CRATE_FILES,
    'Cargo.toml': `${CRATE_FILES['Cargo.toml'] ?? ''}regex = "1"\n`,
    'src/lib.rs': 'pub mod price;\npub mod words;\n',
    'src/words.rs': WORDS,
  });
  const { findings } = analyzeRustSnapshot({
    projectRoot: root,
    part: 'rust',
    policy: { liveRoot: root },
    environment: { ...process.env, XDG_CACHE_HOME: temporaryRoot(), CARGO_TARGET_DIR: undefined },
  });
  const lines = WORDS.split('\n');
  return findings
    .filter(({ rule }) => ANSWERED.test(rule))
    .map(({ rule, location: { line = 0, column = 1 } = {} }) =>
      [rule, String(lines[line - 1]).slice(column - 1)].join(' '),
    )
    .sort();
}

describe.skipIf(!rustE2eEnabled)('results with no failure to answer in the whole preset', () => {
  it('are left out where clippy reports them, and the other results stay', () => {
    expect(answered()).toEqual([
      'expect_used own.find(text).expect("a word");',
      'let_underscore_must_use let _ = Command::new("git").status();',
      'unwrap_used Regex::new(text).unwrap();',
      'unwrap_used std::env::current_dir().unwrap();',
    ]);
  });
});
