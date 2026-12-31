import { describe, expect, it } from 'vitest';
import { exceptionHint } from '../../../../../../shared/rules/exceptions.mts';
import { copiedPairs, copyFindings, engine } from './test-support/copy-report.mts';

const ROOT = 'pub mod one;\npub mod two;\n';
const HINT = exceptionHint('near-duplicate', 'src/two.rs');

function summary(name: string, { upper = 'to_uppercase', limit = '0' } = {}): string {
  return `pub fn ${name}(rows: &[(String, i64)]) -> String {
    let mut total = 0;
    let mut largest = i64::MIN;
    let mut names = Vec::new();
    for (name, amount) in rows {
        if *amount < ${limit} {
            continue;
        }
        total += amount;
        largest = largest.max(*amount);
        names.push(name.${upper}());
    }
    names.sort();
    format!("{total} {largest} {}", names.join(","))
}
`;
}

function queue(name: string): string {
  return `pub struct ${name} {
    items: Vec<u32>,
    limit: usize,
}

impl ${name} {
    pub fn add(&mut self, item: u32) -> bool {
        if self.items.contains(&item) {
            return false;
        }
        if self.items.len() >= self.limit {
            self.items.remove(0);
        }
        self.items.push(item);
        self.items.sort_unstable();
        self.items.dedup();
        self.items.len() < self.limit
    }
}
`;
}

function loader(name: string, clean: string, imports = ''): string {
  return `${imports}pub fn ${name}(text: &str, limit: usize) -> Vec<String> {
    let mut found = Vec::new();
    for line in text.lines() {
        let entry = ${clean}(line);
        if entry.is_empty() || entry.starts_with('#') {
            continue;
        }
        if found.len() >= limit {
            break;
        }
        found.push(entry);
    }
    found.sort();
    found.dedup();
    found
}
`;
}

describe.skipIf(engine === undefined)('large copies that no other Rust check reports', () => {
  it('reports the same function in two modules, at the copy that sorts last', () => {
    const files = {
      'src/lib.rs': ROOT,
      'src/one.rs': summary('summary'),
      'src/two.rs': `use std::fmt;\n\n${summary('summary')}`,
    };

    expect(copiedPairs(files)).toEqual(['src/two.rs summary = src/one.rs:1 summary']);
    expect(
      copyFindings(files).map(({ symbol, location, message }) => ({ symbol, location, message })),
    ).toEqual([
      {
        symbol: 'summary',
        location: { line: 3 },
        message: `summary is a copy of summary (src/one.rs:1) apart from renamed names. Keep one, and call it from both places. ${HINT}`,
      },
    ]);
  });

  it('reports the same function under another name in one file', () => {
    const files = { 'src/lib.rs': `${summary('invoice')}\n${summary('report')}` };

    expect(copiedPairs(files)).toEqual(['src/lib.rs report = src/lib.rs:1 invoice']);
  });

  it('reports a copy whose local names were changed', () => {
    const renamed = summary('collect')
      .replaceAll('total', 'sum')
      .replaceAll('largest', 'top')
      .replaceAll('rows', 'entries');
    const files = { 'src/lib.rs': ROOT, 'src/one.rs': summary('merge'), 'src/two.rs': renamed };

    expect(copiedPairs(files)).toEqual(['src/two.rs collect = src/one.rs:1 merge']);
  });

  it('reports copies that differ in one number, and names both numbers', () => {
    const files = {
      'src/lib.rs': ROOT,
      'src/one.rs': summary('paid'),
      'src/two.rs': summary('large', { limit: '500' }),
    };

    expect(copiedPairs(files)).toEqual(['src/two.rs large = src/one.rs:1 paid']);
    expect(copyFindings(files).map(({ message }) => message)).toEqual([
      `large is a copy of paid (src/one.rs:1) apart from 1 value (500 / 0). Extract one function that takes the differing values as parameters, and call it from both places. ${HINT}`,
    ]);
  });

  it('reports the same method of two types', () => {
    const files = {
      'src/lib.rs': ROOT,
      'src/one.rs': queue('Queue'),
      'src/two.rs': queue('Recent'),
    };

    expect(copiedPairs(files)).toEqual(['src/two.rs Recent::add = src/one.rs:7 Queue::add']);
  });

  it('reports the same async function', () => {
    const asynchronous = summary('summary').replace('pub fn', 'pub async fn');
    const files = { 'src/lib.rs': ROOT, 'src/one.rs': asynchronous, 'src/two.rs': asynchronous };

    expect(copiedPairs(files)).toEqual(['src/two.rs summary = src/one.rs:1 summary']);
  });

  it('reports copies in two crates of one workspace', () => {
    const manifest = (name: string) => `[package]\nname = "${name}"\nversion = "0.1.0"\n`;
    const files = {
      'Cargo.toml': '[workspace]\nmembers = ["api", "index"]\n',
      'api/Cargo.toml': manifest('api'),
      'api/src/lib.rs': summary('summary'),
      'index/Cargo.toml': manifest('index'),
      'index/src/lib.rs': summary('summary'),
    };

    expect(copiedPairs(files)).toEqual(['index/src/lib.rs summary = api/src/lib.rs:1 summary']);
  });

  it('reports copies that call one shared helper', () => {
    const files = {
      'src/lib.rs': `${ROOT}pub mod text;\n`,
      'src/text.rs': 'pub fn clean(line: &str) -> String {\n    line.trim().to_owned()\n}\n',
      'src/one.rs': loader('hosts', 'clean', 'use crate::text::clean;\n\n'),
      'src/two.rs': loader('users', 'clean', 'use crate::text::clean;\n\n'),
    };

    expect(copiedPairs(files)).toEqual(['src/two.rs users = src/one.rs:3 hosts']);
  });

  it('sees one shared helper behind an import and a written path', () => {
    const files = {
      'src/lib.rs': `${ROOT}pub mod text;\n`,
      'src/text.rs': 'pub fn clean(line: &str) -> String {\n    line.trim().to_owned()\n}\n',
      'src/one.rs': loader('hosts', 'clean', 'use crate::text::clean;\n\n'),
      'src/two.rs': loader('users', 'crate::text::clean'),
    };

    expect(copiedPairs(files)).toEqual(['src/two.rs users = src/one.rs:3 hosts']);
  });

  it('reports a copy of five lines', () => {
    const small = (name: string) =>
      `pub fn ${name}(text: &str) -> Option<(String, u32)> {
    let (name, value) = text.trim().split_once('=')?;
    let value = value.trim().parse().ok()?;
    Some((name.trim().to_lowercase(), value))
}
`;
    const files = { 'src/lib.rs': ROOT, 'src/one.rs': small('left'), 'src/two.rs': small('right') };

    expect(copiedPairs(files)).toEqual(['src/two.rs right = src/one.rs:1 left']);
  });
});

describe.skipIf(engine === undefined)('large functions that are no copies to join', () => {
  it('leaves out copies in test code', () => {
    const tests = `#[cfg(test)]\nmod tests {\n${summary('summary')}}\n`;

    expect(copiedPairs({ 'src/lib.rs': `${ROOT}${tests}`, 'src/one.rs': tests })).toEqual([]);
  });

  it.each([
    '// @generated by a schema tool\n',
    '// Code generated by protoc. DO NOT EDIT.\n',
    '/* automatically generated by rust-bindgen 0.69.4 */\n',
    '// File generated from our OpenAPI spec by Castiron. See CONTRIBUTING.md for details.\n',
    '// automatically generated by the FlatBuffers compiler, do not modify\n',
  ])('leaves out copies in a file that starts with %j', (marker) => {
    const files = {
      'src/lib.rs': ROOT,
      'src/one.rs': summary('summary'),
      'src/two.rs': `${marker}${summary('summary')}`,
    };

    expect(copiedPairs(files)).toEqual([]);
  });

  it('leaves out files under src/generated without a header, while checking other folders', () => {
    expect(
      copiedPairs({
        'src/lib.rs': 'pub mod one;\npub mod generated;\n',
        'src/one.rs': summary('summary'),
        'src/generated/pbjson.rs': summary('summary'),
      }),
    ).toEqual([]);
    expect(
      copiedPairs({
        'src/lib.rs': 'pub mod one;\npub mod api;\n',
        'src/one.rs': summary('summary'),
        'src/api/generated/pbjson.rs': summary('summary'),
      }),
    ).toEqual(['src/one.rs summary = src/api/generated/pbjson.rs:1 summary']);
  });

  it('keeps checking a hand-written file that only mentions a generator', () => {
    const files = {
      'src/lib.rs': ROOT,
      'src/one.rs': summary('summary'),
      'src/two.rs': `// Wraps the file generated from our OpenAPI spec by Castiron.\n${summary('summary')}`,
    };

    expect(copiedPairs(files)).toEqual(['src/two.rs summary = src/one.rs:1 summary']);
  });

  it('leaves out examples, which each stand on their own', () => {
    const example = `${summary('summary')}\nfn main() {\n    summary(&[]);\n}\n`;

    expect(copiedPairs({ 'examples/first.rs': example, 'examples/second.rs': example })).toEqual(
      [],
    );
  });

  it('leaves out a build script, which cannot call the crate it builds', () => {
    const script = `${summary('summary')}\nfn main() {\n    summary(&[]);\n}\n`;

    expect(copiedPairs({ 'build.rs': script, 'src/lib.rs': summary('summary') })).toEqual([]);
  });

  it('leaves out methods that only hand their arguments on', () => {
    const forwarding = (name: string) => `pub struct ${name} {
    inner: Box<dyn Storage>,
}

impl Storage for ${name} {
    fn copy_range(
        &self,
        source: &Path,
        target: &Path,
        range: Range<usize>,
        options: &CopyOptions,
        progress: &mut dyn Progress,
        deadline: Instant,
    ) -> Result<Copied, StorageError> {
        self.inner.copy_range(source, target, range, options, progress, deadline)
    }
}
`;
    const files = {
      'src/lib.rs': ROOT,
      'src/one.rs': forwarding('Cached'),
      'src/two.rs': forwarding('Retried'),
    };

    expect(copiedPairs(files)).toEqual([]);
  });

  it('leaves out functions of one shape that do other work', () => {
    const other = summary('other')
      .replace('total += amount', 'total -= amount')
      .replace('largest.max', 'largest.min')
      .replace('names.sort()', 'names.reverse()')
      .replace('i64::MIN', 'i64::MAX')
      .replace('names.push(name.to_uppercase())', 'names.insert(0, name.trim().to_owned())');

    expect(
      copiedPairs({ 'src/lib.rs': ROOT, 'src/one.rs': summary('one'), 'src/two.rs': other }),
    ).toEqual([]);
  });
});
