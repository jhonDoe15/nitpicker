import { describe, expect, it } from 'vitest';
import { runSteps, whole } from './run-steps.mts';

describe('running the steps', () => {
  it('finishes the begun steps after every step has started', () => {
    const seen: string[] = [];

    const failures = runSteps([
      () => {
        seen.push('begin');
        return () => {
          seen.push('finish');
        };
      },
      whole(() => {
        seen.push('whole');
      }),
    ]);

    expect(failures).toEqual([]);
    expect(seen).toEqual(['begin', 'whole', 'finish']);
  });

  it('reports the failures in the order of the steps and runs the other steps', () => {
    const failures = runSteps([
      () => () => {
        throw Object.assign(new Error('late'), { rule: 'types-failed' });
      },
      () => {
        throw new Error('early');
      },
      whole(() => {
        throw Object.assign(new Error('whole'), { rule: 'rules-failed' });
      }),
    ]);

    expect(failures).toEqual([
      { rule: 'types-failed', message: 'late' },
      { rule: 'python-failed', message: 'early' },
      { rule: 'rules-failed', message: 'whole' },
    ]);
  });
});
