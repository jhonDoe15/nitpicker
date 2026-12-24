import { describe, expect, it } from 'vitest';
import { RUNNER_NAMES } from '../../../../preset/test-runner/runners.mts';
import { testKey } from '../../../test-runners/reruns/rerun-verdict.mts';
import { failureGroupLines } from './rerun-groups.mts';

function failures(...names: readonly string[]) {
  return names.map((name) => ({ file: 'a.test.ts', name, assertion: 'boom' }));
}

function keys(...names: readonly string[]): Set<string> {
  return new Set(names.map((name) => testKey('a.test.ts', name)));
}

function lines(names: readonly string[], pinned: Set<string>, loadSensitive: Set<string>) {
  return failureGroupLines(failures(...names), {
    verdict: { pinned, loadSensitive },
    failedCount: names.length,
    runnerName: RUNNER_NAMES.vitest,
  });
}

const PINNED_TWO =
  '2 tests fail only because nitpicker pins `restoreMocks: true` for the coverage run; ' +
  'the same tests pass without it, so coverage, CRAP and mutation were skipped. ' +
  'Create the spy in `beforeEach` or inside the test instead of once in `beforeAll` ' +
  'or a `describe` body, and rerun:';

const SENSITIVE_TWO =
  '2 more tests failed in the first run and passed when rerun, so they look load-sensitive or flaky. ' +
  'Make the assertions independent of timing and machine load, and rerun:';

describe('the failures grouped by what a rerun showed', () => {
  it('lists the genuine, pinned and load-sensitive groups in turn', () => {
    expect(lines(['g', 'p', 'q', 's', 't'], keys('p', 'q'), keys('s', 't'))).toEqual([
      '1 test fails; coverage, CRAP and mutation were skipped. Fix the tests and rerun:',
      '  a.test.ts > g: boom',
      `Also, ${PINNED_TWO}`,
      '  a.test.ts > p: boom',
      '  a.test.ts > q: boom',
      SENSITIVE_TWO,
      '  a.test.ts > s: boom',
      '  a.test.ts > t: boom',
    ]);
  });

  it('leads with the pinned tests when nothing is genuine', () => {
    expect(lines(['p', 'q', 's', 't'], keys('p', 'q'), keys('s', 't'))).toEqual([
      PINNED_TWO,
      '  a.test.ts > p: boom',
      '  a.test.ts > q: boom',
      SENSITIVE_TWO,
      '  a.test.ts > s: boom',
      '  a.test.ts > t: boom',
    ]);
  });

  it('says the run was skipped when every failure passed on rerun', () => {
    expect(lines(['s', 't'], keys(), keys('s', 't'))).toEqual([
      '2 tests failed in the first run and passed when rerun, so they look load-sensitive or flaky; ' +
        'coverage, CRAP and mutation were skipped. ' +
        'Make the assertions independent of timing and machine load, and rerun:',
      '  a.test.ts > s: boom',
      '  a.test.ts > t: boom',
    ]);
  });
});
