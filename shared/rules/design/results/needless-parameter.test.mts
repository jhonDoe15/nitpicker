import { describe, expect, it } from 'vitest';
import { sharedFactFindings } from '../../facts/evaluate.mts';

const FILE = 'src/store.ts';
const HINT =
  ' If this is intended, add {"rule":"needless-parameter","paths":["src/store.ts"],"reason":"..."}' +
  ' to "exceptions" in nitpicker.config.json.';

function findingsOf(row: object) {
  return sharedFactFindings(
    {
      modules: [{ file: FILE, role: 'production' }],
      types: [],
      callables: [],
      needless: [{ file: FILE, line: 4, name: 'save', parameter: 'mode', ...row }],
    },
    { language: 'typescript', analyzerName: 'ts', policy: {}, rules: ['needless-parameter'] },
  );
}

function reported(message: string, value: string) {
  return {
    tool: 'ts',
    rule: 'needless-parameter',
    path: FILE,
    identity: 'needless-parameter:src/store.ts:save.mode',
    message: `${message}${HINT}`,
    classification: 'enforceable',
    symbol: 'save.mode',
    anchor: {
      key: `member:mode:${value}`,
      otherKeys: [`function:save:${value}`],
      moveKey: `save.mode:${value}`,
    },
    location: { line: 4 },
  };
}

describe('needless-parameter', () => {
  it('names the constant every call passes', () => {
    expect(findingsOf({ value: 'true', calls: 3 })).toEqual([
      reported(
        '`save` takes `mode`, but all 3 calls pass `true`. ' +
          'Remove the parameter and fold the value into the body, ' +
          'which drops the branches no caller reaches.',
        'true',
      ),
    ]);
  });

  it('says that no call passes the parameter', () => {
    expect(findingsOf({ value: null, calls: 2 })).toEqual([
      reported(
        '`save` takes `mode`, but none of its 2 calls pass it. ' +
          'Remove the parameter and keep what the body does without it.',
        '',
      ),
    ]);
  });
});
