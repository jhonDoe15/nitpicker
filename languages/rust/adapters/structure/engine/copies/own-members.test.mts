import { describe, expect, it } from 'vitest';
import { copiedPairs, engine } from './test-support/copy-report.mts';

type Queue = { readonly name: string; readonly call: string; readonly member: string };

function queue({ name, call, member }: Queue): string {
  return `pub struct ${name} {
    rows: Vec<String>,
}

impl ${name} {
    pub fn refresh(&mut self, text: &str, limit: usize) -> usize {
        let mut found = 0;
        for line in text.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if found >= limit {
                break;
            }
            ${call};
            found += 1;
        }
        self.rows.sort();
        self.rows.dedup();
        found
    }

    ${member}
}
`;
}

function pairOf(call: string, one: string, two: string): string[] {
  return copiedPairs({
    'src/lib.rs': 'pub mod one;\npub mod two;\n',
    'src/one.rs': queue({ name: 'BatchQueue', call, member: one }),
    'src/two.rs': queue({ name: 'TaskQueue', call, member: two }),
  });
}

const CASES = [
  [
    'a method called on self',
    'self.put(line)',
    'fn put(&mut self, line: &str) { self.rows.push(line.trim().to_owned()) }',
    'fn put(&mut self, line: &str) { self.rows.insert(0, line.to_lowercase()) }',
  ],
  [
    'a function called through Self',
    'self.rows.push(Self::entry(line))',
    'fn entry(line: &str) -> String { line.trim().to_owned() }',
    'fn entry(line: &str) -> String { line.to_lowercase() }',
  ],
  [
    'a constant read through Self',
    'self.rows.push(line.repeat(Self::TIMES))',
    'const TIMES: usize = 2;',
    'const TIMES: usize = 3;',
  ],
] as const;

describe.skipIf(engine === undefined)('members a type declares for itself', () => {
  it.each(CASES)('leaves out methods that use %s, when it differs', (_, call, one, two) => {
    expect(pairOf(call, one, two)).toEqual([]);
  });

  it.each(CASES)('reports methods that use %s, when it is the same', (_, call, one) => {
    expect(pairOf(call, one, one)).toEqual([
      expect.stringMatching(
        /^src\/two\.rs TaskQueue::refresh = src\/one\.rs:\d+ BatchQueue::refresh$/u,
      ),
    ]);
  });
});
