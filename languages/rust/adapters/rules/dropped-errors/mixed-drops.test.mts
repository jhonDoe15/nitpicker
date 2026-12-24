import { describe, expect, it } from 'vitest';
import { engine } from '../test-support/engine-report.mts';
import { droppedLines } from './test-support/dropped-errors.mts';

const CACHE = `use std::fmt::Write as _;
use std::sync::mpsc::Sender;

pub struct Cache<'a> {
    folder: &'a Path,
    changed: Sender<String>,
}

impl Cache<'_> {
    pub fn put(&self, name: &str, text: &str) -> io::Result<()> {
        let target = self.folder.join(name);
        let half = target.with_extension("part");
        fs::create_dir_all(self.folder).ok();
        fs::write(&half, text)?;
        if let Err(error) = fs::rename(&half, &target) {
            let _ = fs::remove_file(&half);
            return Err(error);
        }
        let _ = self.changed.send(name.to_owned());
        self.index(name).ok();
        Ok(())
    }

    fn index(&self, name: &str) -> io::Result<()> {
        let mut line = String::new();
        let _ = writeln!(line, "{name}");
        fs::write(self.folder.join("index"), line)
    }

    pub fn compact(&self, names: &[String]) -> usize {
        let mut kept = 0;
        for name in names {
            match fs::copy(self.folder.join(name), self.folder.join("all").join(name)) {
                Ok(_) => kept += 1,
                Err(error) => tracing::warn!("{name}: {error}"),
            }
        }
        match self.index("all") {
            Ok(()) => {}
            Err(_) => {}
        }
        kept
    }
}

impl Drop for Cache<'_> {
    fn drop(&mut self) {
        self.index("closed").ok();
    }
}
`;

describe.skipIf(engine === undefined)('a file with dropped and handled errors', () => {
  it('reports only the two that nobody learns of', () => {
    expect(droppedLines(CACHE)).toEqual(['self.index(name).ok();', 'match self.index("all") {']);
  });
});
