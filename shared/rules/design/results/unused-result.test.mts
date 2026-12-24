import { describe, expect, it } from 'vitest';
import { sharedFactFindings } from '../../facts/evaluate.mts';

const FILE = 'src/store.ts';
const HINT =
  ' If this is intended, add {"rule":"unused-result","paths":["src/store.ts"],"reason":"..."}' +
  ' to "exceptions" in nitpicker.config.json.';

function findingsOf(row: object) {
  return sharedFactFindings(
    {
      modules: [{ file: FILE, role: 'production' }],
      types: [],
      callables: [],
      unused: [{ file: FILE, line: 4, name: 'save', ...row }],
    },
    { language: 'typescript', analyzerName: 'ts', policy: {}, rules: ['unused-result'] },
  );
}

function reported(message: string) {
  return {
    tool: 'ts',
    rule: 'unused-result',
    path: FILE,
    identity: 'unused-result:src/store.ts:save',
    message: `${message}${HINT}`,
    classification: 'descriptive',
    symbol: 'save',
    location: { line: 4 },
  };
}

describe('unused-result', () => {
  it('reports a value that every call drops, report-only', () => {
    expect(findingsOf({ calls: 3, failure: null })).toEqual([
      reported(
        '`save` returns a value and all 3 calls drop it. ' +
          'Stop building the value, or make a caller use it.',
      ),
    ]);
  });

  it('names the failure that is dropped', () => {
    expect(findingsOf({ calls: 1, failure: 'error' })).toEqual([
      reported(
        '`save` returns a value and its only call drops it. ' +
          'The value has an `error` member, so a failure may be dropped unseen: ' +
          'handle it at the call, or stop returning it.',
      ),
    ]);
  });
});
