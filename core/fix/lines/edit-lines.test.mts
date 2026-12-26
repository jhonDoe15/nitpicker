import { describe, expect, it } from 'vitest';
import { isLeftOut, originalEditLines } from './edit-lines.mts';

const ORIGINAL = 'a\nb\nc\n';

function lines(snapshot: unknown, ...edits: readonly Readonly<Record<string, unknown>>[]) {
  const original = originalEditLines((name) => (name === 'a.txt' ? ORIGINAL : undefined), snapshot);
  return original({ fix: { edits: edits.map((edit) => ({ type: 'replace', ...edit })) } });
}

const CURRENT = { read: () => 'new\na\nb\nc\n' };

describe('originalEditLines', () => {
  it('maps the range of an edit back to the lines of the original file', () => {
    expect(lines(CURRENT, { path: 'a.txt', start: 6, end: 8 })).toEqual([[2, 2]]);
  });

  it.each([
    ['a snapshot that cannot be read', {}, { path: 'a.txt', start: 0, end: 1 }],
    ['no snapshot', undefined, { path: 'a.txt', start: 0, end: 1 }],
    ['a file without an original', CURRENT, { path: 'b.txt', start: 0, end: 1 }],
    ['an edit without a range', CURRENT, { path: 'a.txt' }],
    ['an edit that replaces no range', CURRENT, { type: 'delete', path: 'a.txt' }],
  ])('knows no lines for %s', (_name, snapshot, edit) => {
    expect(lines(snapshot, edit)).toBeUndefined();
  });
});

describe('isLeftOut', () => {
  const finding = { tool: 't', rule: 'r', path: 'a.txt', line: 2 };
  const leftOut = [{ ...finding, lines: [[2, 2] as const], reason: 'broke' }];

  it.each([
    ['edits the left out lines', [[2, 2] as const], true],
    ['edits other lines', [[9, 9] as const], false],
    ['has no known lines', undefined, false],
  ])('judges a fix that %s', (_name, edited, expected) => {
    expect(isLeftOut(leftOut, { fix: { finding, edits: [] } }, edited)).toBe(expected);
  });
});
