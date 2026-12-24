import { describe, expect, it } from 'vitest';
import { copiedPairs, engine } from './test-support/copy-report.mts';

const LIB = 'pub mod archive;\npub mod backup;\npub mod schema;\npub mod store;\n';

const STORE = `use crate::schema::{folders, notes};

pub struct Report {
    pub written: usize,
    pub skipped: Vec<String>,
}

pub fn folders_of(owner: &OwnerId, connection: &mut Connection) -> Result<Vec<Folder>, StoreError> {
    let limit = page_size();
    folders::table
        .filter(folders::owner_id.eq(owner))
        .filter(folders::deleted_at.is_null())
        .order(folders::created_at.desc())
        .limit(limit)
        .load::<Folder>(connection)
        .map_err(|error| StoreError::read("folders", error))
}

pub fn notes_of(owner: &OwnerId, connection: &mut Connection) -> Result<Vec<Note>, StoreError> {
    let limit = page_size();
    notes::table
        .filter(notes::owner_id.eq(owner))
        .filter(notes::deleted_at.is_null())
        .order(notes::created_at.desc())
        .limit(limit)
        .load::<Note>(connection)
        .map_err(|error| StoreError::read("notes", error))
}
`;

function writer(name: string, header: string, line: string): string {
  return `use crate::store::Report;
use std::fs;
use std::io;
use std::path::Path;

const HEADER: &str = "${header}";

fn line(name: &str) -> String {
    ${line}
}

pub fn ${name}(folder: &Path, names: &[String]) -> io::Result<Report> {
    let mut report = Report { written: 0, skipped: Vec::new() };
    let mut text = String::from(HEADER);
    for name in names {
        if name.starts_with('.') {
            report.skipped.push(name.clone());
            continue;
        }
        text.push_str(&line(name));
        report.written += 1;
    }
    fs::create_dir_all(folder)?;
    fs::write(folder.join("index"), text)?;
    Ok(report)
}

pub fn free_name(folder: &Path, wanted: &str) -> String {
    let mut candidate = wanted.to_owned();
    let mut attempt = 1;
    while folder.join(&candidate).exists() {
        attempt += 1;
        candidate = match wanted.rsplit_once('.') {
            Some((stem, ending)) => format!("{stem}-{attempt}.{ending}"),
            None => format!("{wanted}-{attempt}"),
        };
    }
    candidate
}
`;
}

describe.skipIf(engine === undefined)('a project with real and apparent copies', () => {
  it('reports only the function that means the same in both files', () => {
    const files = {
      'src/lib.rs': LIB,
      'src/schema.rs': 'diesel::table! { folders (id) { id -> Text, } }\n',
      'src/store.rs': STORE,
      'src/archive.rs': writer('archive', 'archive 1', 'format!("{name}\\n")'),
      'src/backup.rs': writer('backup', 'backup 4', 'name.escape_default().to_string()'),
    };

    expect(copiedPairs(files)).toEqual(['src/backup.rs free_name = src/archive.rs:29 free_name']);
  });
});
