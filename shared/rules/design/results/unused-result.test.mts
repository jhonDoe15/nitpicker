import { describe, expect, it } from 'vitest';
import { sharedFactFindings } from '../../facts/evaluate.mts';

const FILE = 'src/store.ts';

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

describe('unused-result', () => {
  it('reports a value that every call drops, report-only', () => {
    const [finding] = findingsOf({ calls: 3, failure: null });

    expect(finding?.rule).toBe('unused-result');
    expect(finding?.classification).toBe('descriptive');
    expect(finding?.location).toMatchObject({ line: 4 });
    expect(finding?.message).toContain(
      '`save` returns a value and all 3 calls drop it. Stop building the value, or make a caller use it.',
    );
  });

  it('names the failure that is dropped', () => {
    const [finding] = findingsOf({ calls: 1, failure: 'error' });

    expect(finding?.message).toContain('its only call drops it');
    expect(finding?.message).toContain('an `error` member');
  });
});
