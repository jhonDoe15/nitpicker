import { describe, expect, it } from 'vitest';
import { sharedFactFindings } from '../../../facts/evaluate.mts';

const FILE = 'src/store.ts';

function exceptionHint(rule: string) {
  return ` If this is intended, add {"rule":"${rule}","paths":["${FILE}"],"reason":"..."} to "exceptions" in nitpicker.config.json.`;
}

function messageFor(rule: string, rows: object, classification = 'descriptive') {
  const [finding] = sharedFactFindings(
    { modules: [{ file: FILE, role: 'production' }], types: [], callables: [], ...rows },
    { language: 'typescript', analyzerName: 'ts', policy: {}, rules: [rule] },
  );
  expect(finding?.classification).toBe(classification);
  return finding?.message;
}

function stepMessage(step: object) {
  const row = { file: FILE, line: 4, name: 'parse', calls: 3, files: 2, step };
  return messageFor('repeated-caller-step', { steps: [row] });
}

function unreadMessage(fields: readonly string[], calls: number) {
  const row = { file: FILE, line: 4, name: 'useOrders', fields, calls };
  return messageFor('unread-result-field', { unread: [row] }, 'enforceable');
}

describe('repeated-caller-step', () => {
  it('names the fallback every caller adds', () => {
    expect(stepMessage({ kind: 'default', operator: '??', value: "'/'" })).toBe(
      "All 3 callers of `parse` add the same fallback, `?? '/'`. Return that value from `parse`, so that no caller has to know it." +
        exceptionHint('repeated-caller-step'),
    );
  });

  it('names the function every caller passes the result to', () => {
    expect(stepMessage({ kind: 'passed', into: 'remembered', file: 'src/kept.ts' })).toBe(
      'All 3 callers of `parse` only pass its result to `remembered` (src/kept.ts). Do that step inside `parse` ' +
        'and return the finished result, so that no caller can forget it.' +
        exceptionHint('repeated-caller-step'),
    );
  });
});

describe('unread-result-field', () => {
  it('names the fields no caller reads', () => {
    expect(unreadMessage(['reset', 'raw'], 2)).toBe(
      '`useOrders` returns `reset` and `raw`, but none of its 2 callers reads them. ' +
        'Remove what no caller reads, with the code that only fills it.' +
        exceptionHint('unread-result-field'),
    );
  });

  it('asks to handle a failure its only caller does not read', () => {
    expect(unreadMessage(['error'], 1)).toBe(
      '`useOrders` returns `error`, but its only caller does not read it. ' +
        'Show or handle `error` where the result is used, or remove what no caller reads.' +
        exceptionHint('unread-result-field'),
    );
  });
});
