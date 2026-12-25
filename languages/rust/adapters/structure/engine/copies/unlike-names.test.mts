import { describe, expect, it } from 'vitest';
import { copiedPairs, engine } from './test-support/copy-report.mts';

const ROOT = 'pub mod one;\npub mod two;\n';

function scan(name: string, parsed: string, before = ''): string {
  return `${before}pub fn ${name}(text: &str, limit: usize) -> Vec<String> {
    let mut found = Vec::new();
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if found.len() >= limit {
            break;
        }
        found.push(${parsed});
    }
    found.sort();
    found.dedup();
    found
}
`;
}

const TRIMMED = 'fn entry(line: &str) -> String {\n    line.trim().to_owned()\n}\n\n';
const SPLIT =
  "fn entry(line: &str) -> String {\n    line.split(':').rev().collect::<Vec<_>>().concat()\n}\n\n";

function pairOf(one: string, two: string, rest: Readonly<Record<string, string>> = {}): string[] {
  return copiedPairs({ 'src/lib.rs': ROOT, 'src/one.rs': one, 'src/two.rs': two, ...rest });
}

describe.skipIf(engine === undefined)('one name for different items', () => {
  it('does not call functions the same when each calls the helper of its own module', () => {
    const one = scan('hosts', 'entry(line)', TRIMMED);
    const two = scan('users', 'entry(line)', SPLIT);

    expect(pairOf(one, two)).toEqual([]);
  });

  it('does not call them the same when each imports another helper of that name', () => {
    const files = {
      'src/lib.rs': `${ROOT}pub mod hosts;\npub mod users;\n`,
      'src/hosts.rs': TRIMMED.replace('fn entry', 'pub fn entry'),
      'src/users.rs': SPLIT.replace('fn entry', 'pub fn entry'),
    };
    const one = scan('read_hosts', 'entry(line)', 'use crate::hosts::entry;\n\n');
    const two = scan('read_users', 'entry(line)', 'use crate::users::entry;\n\n');

    expect(pairOf(one, two, files)).toEqual([]);
  });

  it('does not call them the same when the constant they share has two values', () => {
    const parsed = 'line.trim_start_matches(PREFIX).to_owned()';
    const one = scan('hosts', parsed, 'const PREFIX: &str = "host=";\n\n');
    const two = scan('users', parsed, 'const PREFIX: &str = "user=";\n\n');

    expect(pairOf(one, two)).toEqual([]);
  });

  it('does not call them the same when they build the type of their own module', () => {
    const type = (body: string) =>
      `struct Entry(String);\n\nimpl Entry {\n    fn read(line: &str) -> String {\n        ${body}\n    }\n}\n\n`;
    const one = scan('hosts', 'Entry::read(line)', type('line.trim().to_owned()'));
    const two = scan('users', 'Entry::read(line)', type('line.to_uppercase()'));

    expect(pairOf(one, two)).toEqual([]);
  });

  it('reports them when the helper itself is the same in both modules', () => {
    const one = scan('hosts', 'entry(line)', TRIMMED);
    const two = scan('users', 'entry(line)', TRIMMED);

    expect(pairOf(one, two)).toEqual(['src/two.rs users = src/one.rs:5 hosts']);
  });

  it('reports them when two imports lead to one helper', () => {
    const files = {
      'src/lib.rs': `${ROOT}pub mod text;\n`,
      'src/text.rs': TRIMMED.replace('fn entry', 'pub fn entry'),
    };
    const one = scan('hosts', 'entry(line)', 'use crate::text::entry;\n\n');
    const two = scan('users', 'text::entry(line)', 'use crate::text;\n\n');

    expect(pairOf(one, two, files)).toEqual(['src/two.rs users = src/one.rs:3 hosts']);
  });
});

function listed(
  table: string,
  column: string,
  key: string,
  message = 'Error loading rows',
): string {
  return `use crate::schema::${table};

pub fn by_${column}(id: &${key}, connection: &mut Connection, limit: i64) -> Vec<Row> {
    let started = Instant::now();
    let rows = ${table}::table
        .filter(${table}::${column}.eq(id))
        .order(${table}::created_at.desc())
        .limit(limit)
        .load::<Row>(connection)
        .expect("${message}");
    record("load", started.elapsed());
    rows
}
`;
}

describe.skipIf(engine === undefined)('queries on the tables of a schema', () => {
  it('leaves out two queries on two tables, whose types no parameter can take', () => {
    expect(
      pairOf(listed('folders', 'user_id', 'UserId'), listed('ciphers', 'user_id', 'UserId')),
    ).toEqual([]);
  });

  it('leaves out two queries on two tables that also differ in text and key type', () => {
    const one = listed('folders', 'user_id', 'UserId', 'Error loading folders');
    const two = listed('groups', 'organization_id', 'OrganizationId', 'Error loading groups');

    expect(pairOf(one, two)).toEqual([]);
  });

  it('leaves out two queries on two columns of one table', () => {
    expect(
      pairOf(listed('groups', 'id', 'GroupId'), listed('groups', 'external_id', 'GroupId')),
    ).toEqual([]);
  });

  it('reports two queries on one table that differ in a value', () => {
    const recent = listed('folders', 'user_id', 'UserId').replace('by_user_id', 'recent');
    const all = listed('folders', 'user_id', 'UserId', 'Error loading all').replace(
      'by_user_id',
      'all',
    );

    expect(pairOf(all, recent)).toEqual(['src/two.rs recent = src/one.rs:3 all']);
  });

  it('reports copies that differ in the function of a module they call', () => {
    const one = scan('hosts', 'text::lower(line)', 'use crate::text;\n\n');
    const two = scan('users', 'text::upper(line)', 'use crate::text;\n\n');
    const files = {
      'src/lib.rs': `${ROOT}pub mod text;\n`,
      'src/text.rs':
        'pub fn lower(line: &str) -> String {\n    line.to_lowercase()\n}\n\npub fn upper(line: &str) -> String {\n    line.to_uppercase()\n}\n',
    };

    expect(pairOf(one, two, files)).toEqual(['src/two.rs users = src/one.rs:3 hosts']);
  });

  it('reports copies that differ in the variant of one enum', () => {
    const one = scan('hosts', 'read(line, Side::Left)', 'use crate::side::{read, Side};\n\n');
    const two = scan('users', 'read(line, Side::Right)', 'use crate::side::{read, Side};\n\n');
    const files = {
      'src/lib.rs': `${ROOT}pub mod side;\n`,
      'src/side.rs':
        'pub enum Side {\n    Left,\n    Right,\n}\n\npub fn read(line: &str, _side: Side) -> String {\n    line.to_owned()\n}\n',
    };

    expect(pairOf(one, two, files)).toEqual(['src/two.rs users = src/one.rs:3 hosts']);
  });
});

function modifiers(library: string, type: string): string {
  const added = ['SHIFT', 'ALT', 'CONTROL', 'SUPER']
    .map((flag) =>
      [
        `        if pressed.contains(Pressed::${flag}) {`,
        `            result.insert(Modifiers::${flag});`,
        '        }',
      ].join('\n'),
    )
    .join('\n');
  return `use crate::keyboard::Modifiers;

impl From<${library}::event::${type}> for Modifiers {
    fn from(pressed: ${library}::event::${type}) -> Self {
        use ${library}::event::${type} as Pressed;
        let mut result = Modifiers::NONE;
${added}
        result
    }
}
`;
}

function provider(source: string): string {
  return `use crate::dao::${source};
use crate::Provider;

impl TryFrom<${source}> for Provider {
    type Error = anyhow::Error;

    fn try_from(row: ${source}) -> anyhow::Result<Self> {
        Ok(Self {
            id: row.id.to_string(),
            name: row.display_name.trim().to_owned(),
            address: row.address.unwrap_or_default(),
            created_at: row.created_at.into(),
            updated_at: row.updated_at.into(),
            status: row.status.parse()?,
        })
    }
}
`;
}

describe.skipIf(engine === undefined)('conversions from two types', () => {
  it('leaves out conversions from the types of two libraries', () => {
    expect(
      pairOf(modifiers('termina', 'Modifiers'), modifiers('crossterm', 'KeyModifiers')),
    ).toEqual([]);
  });

  it('leaves out conversions into the types of two libraries', () => {
    const into = (library: string, type: string) =>
      modifiers(library, type)
        .replace(
          `From<${library}::event::${type}> for Modifiers`,
          `From<Modifiers> for ${library}::event::${type}`,
        )
        .replace(`pressed: ${library}::event::${type}`, 'pressed: Modifiers')
        .replace('Modifiers::NONE', 'Pressed::NONE')
        .replaceAll('(Pressed::', '(Held::')
        .replaceAll('(Modifiers::', '(Pressed::')
        .replaceAll('(Held::', '(Modifiers::');

    expect(pairOf(into('termina', 'Modifiers'), into('crossterm', 'KeyModifiers'))).toEqual([]);
  });

  it('leaves out conversions that read the same fields of two types', () => {
    expect(pairOf(provider('GithubRow'), provider('GitlabRow'))).toEqual([]);
  });

  it('reports two conversions from one type that check it the same way', () => {
    const checked = (name: string) => `pub struct ${name}(String);

impl TryFrom<String> for ${name} {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let known = |letter: char| letter.is_ascii_alphanumeric() || letter == '-' || letter == '_';
        if text.is_empty() || text.len() > 400 {
            return Err(format!("{text} has a wrong length"));
        }
        if !text.chars().all(known) {
            return Err(format!("{text} has a wrong letter"));
        }
        Ok(Self(text))
    }
}
`;

    expect(pairOf(checked('IndexName'), checked('TaskName'))).toEqual([
      'src/two.rs TaskName::try_from = src/one.rs:6 IndexName::try_from',
    ]);
  });
});
