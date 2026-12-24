import { describe, expect, it } from 'vitest';
import { sharedFactFindings } from '../../../facts/evaluate.mts';

const FILE = 'src/store.ts';

function messageFor(rule: string, rows: object) {
  const [finding] = sharedFactFindings(
    { modules: [{ file: FILE, role: 'production' }], types: [], callables: [], ...rows },
    { language: 'typescript', analyzerName: 'ts', policy: {}, rules: [rule] },
  );
  expect(finding?.classification).toBe('descriptive');
  return finding?.message;
}

function stepMessage(step: object) {
  const row = { file: FILE, line: 4, name: 'parse', calls: 3, files: 2, step };
  return messageFor('repeated-caller-step', { steps: [row] });
}

function unreadMessage(fields: readonly string[], calls: number) {
  const row = { file: FILE, line: 4, name: 'useOrders', fields, calls };
  return messageFor('unread-result-field', { unread: [row] });
}

describe('repeated-caller-step', () => {
  it('names the fallback every caller adds', () => {
    expect(stepMessage({ kind: 'default', operator: '??', value: "'/'" })).toContain(
      "All 3 callers of `parse` add the same fallback, `?? '/'`.",
    );
  });

  it('names the function every caller passes the result to', () => {
    expect(stepMessage({ kind: 'passed', into: 'remembered', file: 'src/kept.ts' })).toContain(
      'All 3 callers of `parse` only pass its result to `remembered` (src/kept.ts).',
    );
  });
});

describe('unread-result-field', () => {
  it('names the fields no caller reads', () => {
    expect(unreadMessage(['reset', 'raw'], 2)).toContain(
      '`useOrders` returns `reset` and `raw`, but none of its 2 callers reads them. ' +
        'Remove what no caller reads, with the code that only fills it.',
    );
  });

  it('asks to handle a failure its only caller does not read', () => {
    expect(unreadMessage(['error'], 1)).toContain(
      'but its only caller does not read it. Show or handle `error` where the result is used',
    );
  });
});
