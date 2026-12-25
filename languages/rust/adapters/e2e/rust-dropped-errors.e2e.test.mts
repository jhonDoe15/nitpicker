import { describe, expect, it } from 'vitest';
import { temporaryRootMaker, writeFiles } from '../../../../core/test-support/temporary-roots.mts';
import { loadLanguages } from '../../../../core/languages/language-table.mts';
import { analyzeRustSnapshot } from '../rust-runner.mts';
import { CRATE_FILES } from './test-support/rust-fixtures.mts';

await loadLanguages(['rust']);

const rustE2eEnabled = process.env['NITPICKER_RUST_E2E'] === '1';
const temporaryRoot = temporaryRootMaker('rust-dropped-errors-');
const DROPPED = /let_underscore_must_use|no-silent-error-drop/u;

const STORE = `use std::fmt::Write as _;
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::{fs, time::Duration};

pub struct Store {
    pub path: PathBuf,
    pub changed: Sender<u32>,
}

impl Store {
    pub fn save(&self, value: u32) {
        let mut text = String::new();
        let _ = write!(text, "{value}");
        let _ = fs::write(&self.path, &text);
        let _ = self.changed.send(value);
    }

    pub fn wait(&self, stream: &TcpStream) {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}
`;

function dropped(): string[] {
  const root = temporaryRoot();
  writeFiles(root, {
    ...CRATE_FILES,
    'src/lib.rs': 'pub mod price;\npub mod store;\n',
    'src/store.rs': STORE,
  });
  const { findings } = analyzeRustSnapshot({
    projectRoot: root,
    part: 'rust',
    policy: { liveRoot: root },
    environment: { ...process.env, XDG_CACHE_HOME: temporaryRoot(), CARGO_TARGET_DIR: undefined },
  });
  const lines = STORE.split('\n');
  return findings
    .filter(({ rule }) => DROPPED.test(rule))
    .map(({ rule, location }) => `${rule} ${String(lines[(location?.line ?? 0) - 1]).trim()}`)
    .sort();
}

describe.skipIf(!rustE2eEnabled)('dropped errors in the whole preset', () => {
  it('reports each place once, and none where nothing is lost', () => {
    expect(dropped()).toEqual([
      'let_underscore_must_use let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));',
      'no-silent-error-drop let _ = fs::write(&self.path, &text);',
    ]);
  });
});
