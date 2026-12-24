import { describe, expect, it } from 'vitest';
import { withoutDeadCode } from './reported-once.mts';
import type { FindingRow } from '../../rust-types.mts';

function finding(
  rule: string,
  message: string,
  place: { line: number; path?: string },
): FindingRow {
  return {
    tool: rule.startsWith('no-') ? 'rust-rules' : 'rustc',
    rule,
    path: place.path ?? 'src/lib.rs',
    identity: `${rule}:${message}:${String(place.line)}`,
    message,
    classification: 'enforceable',
    location: { line: place.line },
  };
}

function unused(name: string, line: number, path?: string): FindingRow {
  const message = `Nothing in the repository uses the public item \`${name}\`, and so on.`;
  return finding('no-unused-public-item', message, {
    line,
    ...(path === undefined ? {} : { path }),
  });
}

describe('withoutDeadCode', () => {
  it('leaves an unused public item to rustc where rustc names it', () => {
    const elsewhere = unused('lone', 1, 'src/other.rs');
    const other = finding('no-handwritten-derive', 'Derive `lone`.', { line: 1 });
    const built = [
      finding('dead_code', 'function `lone` is never used', { line: 1 }),
      finding('unreachable_pub', 'unreachable `kept` item', { line: 2 }),
    ];

    expect(
      withoutDeadCode([unused('lone', 1), unused('kept', 2), elsewhere, other], built),
    ).toEqual([unused('kept', 2), elsewhere, other]);
  });

  it('knows every method of a group that rustc reports at the first one', () => {
    const built = [
      finding('dead_code', 'methods `first` and `second` are never used', { line: 3 }),
    ];

    expect(withoutDeadCode([unused('first', 3), unused('second', 7)], built)).toEqual([]);
  });

  it('goes by the line when rustc names no item', () => {
    const built = [finding('dead_code', 'multiple methods are never used', { line: 3 })];

    expect(withoutDeadCode([unused('first', 3), unused('second', 7)], built)).toEqual([
      unused('second', 7),
    ]);
  });

  it('keeps an unused type whose field rustc reports on the same line', () => {
    const built = [finding('dead_code', 'field `at` is never read', { line: 1 })];

    expect(withoutDeadCode([unused('Named', 1), unused('at', 5)], built)).toHaveLength(2);
  });
});
