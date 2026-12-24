import { describe, expect, it } from 'vitest';
import { exceptionHint } from '../../../../../../shared/rules/exceptions.mts';
import { copiedPairs, copyFindings, engine } from './test-support/copy-report.mts';

const ROOT = 'pub mod one;\npub mod two;\n';
const MANIFEST =
  '[package]\nname = "shop"\nversion = "0.1.0"\nedition = "2021"\n\n[dependencies]\nanyhow = "1"\n';

type Scan = { readonly parsed?: string; readonly before?: string; readonly result?: string };

function scan(name: string, { parsed = 'line.to_owned()', before = '', result }: Scan): string {
  return `${before}pub fn ${name}(text: &str, limit: usize) -> ${result ?? 'Vec<String>'} {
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
    ${result === undefined ? 'found' : 'Ok(found)'}
}
`;
}

function pairOf(one: Scan, two: Scan, rest: Readonly<Record<string, string>> = {}): string[] {
  return copiedPairs({
    'Cargo.toml': MANIFEST,
    'src/lib.rs': ROOT,
    'src/one.rs': scan('hosts', one),
    'src/two.rs': scan('users', two),
    ...rest,
  });
}

const helper = (body: string) =>
  `pub fn entry(line: &str) -> String {\n    line.${body}().to_owned()\n}\n\n`;

describe.skipIf(engine === undefined)('names that stand for different items', () => {
  it('leaves out a call of another module beside a call of an own function of that name', () => {
    const own = { parsed: 'entry(line)', before: helper('trim_end') };
    const other = { parsed: 'text::entry(line)', before: 'use crate::text;\n\n' };
    const files = {
      'src/lib.rs': `${ROOT}pub mod text;\n`,
      'src/text.rs': helper('trim_start'),
    };

    expect(pairOf(own, other, files)).toEqual([]);
  });

  it('leaves out functions that each lock the shared state of their module', () => {
    const own = {
      parsed: 'SEEN.lock().unwrap().add(line)',
      before: 'static SEEN: Mutex<Seen> = Mutex::new(Seen::new());\n\n',
    };

    expect(pairOf(own, own)).toEqual([]);
  });

  it('reports only equal lines of functions that return the type of their own module', () => {
    const own = (field: string) => ({
      result: 'Result<Vec<String>, Failure>',
      before: `pub struct Failure {\n    ${field}: u32,\n}\n\n`,
    });
    const files = {
      'src/lib.rs': ROOT,
      'src/one.rs': scan('hosts', own('line')),
      'src/two.rs': scan('users', own('code')),
    };

    expect(copyFindings(files).map(({ message }) => message)).toEqual([
      expect.stringMatching(/^users is a copy of hosts \(src\/one\.rs:5\) in lines /u),
    ]);
  });

  it('reports only the lines around a local value of a type each module declares for itself', () => {
    const own = (name: string, type: string) =>
      scan(name, { before: `type Lines = ${type}<String>;\n\n` }).replace(
        'let mut found =',
        'let mut found: Lines =',
      );
    const files = {
      'src/lib.rs': ROOT,
      'src/one.rs': own('hosts', 'Vec'),
      'src/two.rs': own('users', 'VecDeque'),
    };

    expect(copyFindings(files).map(({ message }) => message)).toEqual([
      expect.stringMatching(
        /^users is a copy of hosts \(src\/one\.rs:3\) in lines 5-15 here and 5-15 there\./u,
      ),
    ]);
  });

  it('leaves out queries that import the tables and columns they read', () => {
    const query = (name: string, table: string, column: string) =>
      `use crate::schema::${table}::dsl::{${column}, ${table}};

pub fn ${name}(id: i64, connection: &mut Connection) -> usize {
    let started = Instant::now();
    let removed = delete(${table}.filter(${column}.eq(id)))
        .execute(connection)
        .expect("Error deleting rows");
    record("delete", started.elapsed());
    removed
}
`;
    const files = {
      'Cargo.toml': MANIFEST,
      'src/lib.rs': `${ROOT}pub mod schema;\n`,
      'src/schema.rs': 'diesel::table! { hosts (id) { id -> Int8, } }\n',
      'src/one.rs': query('drop_hosts', 'hosts', 'zone_id'),
      'src/two.rs': query('drop_users', 'users', 'group_id'),
    };

    expect(copiedPairs(files)).toEqual([]);
  });

  const REVIEW = `
pub fn review(connection: &mut Connection) -> usize {
    let started = Instant::now();
    let changed = update(report_combined::table)
        .set(report_combined::reviewed.eq(true))
        .execute(connection)
        .expect("Error updating rows");
    record("update", started.elapsed());
    changed
}
`;
  const lookup = (name: string, column: string) => `
pub async fn ${name}(id: ReportId, pool: &mut Pool, person: &Person) -> Result<Self> {
    let connection = &mut get_connection(pool).await?;
    let mut query = joins(person.id).select(all_columns()).into_boxed();
    query = query.filter(${column}.eq(id));
    query.first(connection).await.with_error(ErrorType::NotFound)
}
`;

  it.each([
    ['in another function', REVIEW],
    ['nowhere', ''],
  ])('compares columns of a table the project names %s', (_, elsewhere) => {
    const files = {
      'src/lib.rs': `pub mod schema;\npub mod views;\nuse schema::report_combined;\n${elsewhere}`,
      'src/schema.rs': 'diesel::table! { report_combined (id) { id -> Int8, } }\n',
    };
    const views = `use crate::schema::report_combined;\n${lookup('read_comment', 'report_combined::comment_id')}${lookup('read_post', 'report_combined::post_id')}`;

    expect(copiedPairs({ ...files, 'src/views.rs': views })).toHaveLength(elsewhere ? 0 : 1);
  });

  it('reports only equal lines of methods whose associated type is another one in each', () => {
    const own = (name: string) =>
      scan(name, {}).replace('text: &str', 'form: &Self::Form').replace('text.', 'form.text.');
    const saved = (trait: string, name: string) =>
      `pub struct ${name}Form;\n\nimpl ${trait} for Row {\n    type Form = ${name}Form;\n\n${own('save').replace('pub ', '')}}\n`;
    const files = { 'src/lib.rs': `${saved('Hosted', 'Host')}\n${saved('Used', 'User')}` };

    expect(copyFindings(files).map(({ message }) => message)).toEqual([
      expect.stringMatching(/^Row::save#2 is a copy of Row::save \(src\/lib\.rs:6\) in lines /u),
    ]);
  });

  it('leaves out the binaries of one package that each have their own helper', () => {
    const binary = (body: string) =>
      `${scan('hosts', { parsed: 'entry(line)', before: helper(body) })}\nfn main() {}\n`;
    const files = {
      'Cargo.toml': MANIFEST,
      'src/bin/one.rs': binary('trim_start'),
      'src/bin/two.rs': binary('trim_end'),
    };

    expect(copiedPairs(files)).toEqual([]);
  });
});

describe.skipIf(engine === undefined)('names that stand for one item', () => {
  const REPORTED = /^src\/two\.rs users = src\/one\.rs:\d+ hosts$/u;

  it.each([
    [
      'a type of a crate, where one file also imports the macro of that name',
      { result: 'Result<Vec<String>>', before: 'use anyhow::Result;\n\n' },
      { result: 'Result<Vec<String>>', before: 'use anyhow::{anyhow, Result};\n\n' },
    ],
    [
      'names a glob import may bring in',
      { parsed: 'entry(line)', before: 'use one_crate::*;\n\n' },
      { parsed: 'entry(line)', before: 'use other_crate::*;\n\n' },
    ],
    [
      'types of the same definition',
      { parsed: 'Entry(line)', before: "pub struct Entry<'a>(&'a str);\n\n" },
      { parsed: 'Entry(line)', before: "pub struct Entry<'a>(&'a str);\n\n" },
    ],
  ])('reports copies that share %s', (_, one, two) => {
    expect(pairOf(one, two)).toEqual([expect.stringMatching(REPORTED)]);
  });

  it('names both functions when copies call the same function of two types', () => {
    const files = {
      'src/lib.rs': ROOT,
      'src/one.rs': scan('hosts', { parsed: 'u64::from(line.len())' }),
      'src/two.rs': scan('users', { parsed: 'u32::from(line.len())' }),
    };

    expect(copyFindings(files).map(({ message }) => message)).toEqual([
      `users is a copy of hosts (src/one.rs:1) apart from 1 value (u32::from / u64::from). Extract one function that takes the differing values as parameters, and call it from both places. ${exceptionHint('near-duplicate', 'src/two.rs')}`,
    ]);
  });
});
