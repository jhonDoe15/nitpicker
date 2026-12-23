import { describe, expect, it } from 'vitest';
import { sharedFactFindings } from '../../facts/evaluate.mts';

const FILE = 'src/store.ts';

function messageFor(row: object) {
  const [finding] = sharedFactFindings(
    {
      modules: [{ file: FILE, role: 'production' }],
      types: [],
      callables: [],
      needless: [{ file: FILE, line: 4, name: 'save', parameter: 'mode', ...row }],
    },
    { language: 'typescript', analyzerName: 'ts', policy: {}, rules: ['needless-parameter'] },
  );
  expect(finding?.classification).toBe('descriptive');
  return finding?.message;
}

describe('needless-parameter', () => {
  it('names the constant every call passes', () => {
    expect(messageFor({ value: 'true', calls: 3 })).toContain(
      '`save` takes `mode`, but all 3 calls pass `true`.',
    );
  });

  it('says that no call passes the parameter', () => {
    expect(messageFor({ value: null, calls: 2 })).toContain(
      '`save` takes `mode`, but none of its 2 calls pass it.',
    );
  });
});
