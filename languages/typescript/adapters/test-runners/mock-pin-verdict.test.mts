import { afterEach, describe, expect, it, vi } from 'vitest';
import { mockPinVerdict } from './mock-pin-rerun.mts';
import { testOptions } from './test-support/test-options.mts';
import type { TestOptions, TestReport, TestRun } from './typed/runner-types.mts';

const OPTIONS = testOptions({ projectRoot: '/p' });
const NOTE = 'nitpicker: restoreMocks check: ';

function runOf(report: TestReport, runnerName = 'Vitest'): TestRun {
  return { failed: true, report, result: { status: 1, stdout: '', stderr: '' }, runnerName };
}

function fileReport(status: string, assertion: object): TestReport {
  return { testResults: [{ name: '/p/a.test.ts', status, assertionResults: [assertion] }] };
}

const FAILING = fileReport('failed', { status: 'failed', fullName: 'adds' });
const PASSING = fileReport('passed', { status: 'passed', fullName: 'adds' });

async function verdict(
  first: TestRun,
  reruns: readonly (() => TestReport)[],
  options: TestOptions = OPTIONS,
): Promise<{ pinned: string[]; loadSensitive: string[]; notes: string[]; pins: boolean[] }> {
  const notes: string[] = [];
  const pins: boolean[] = [];
  const result = await mockPinVerdict(options, first, {
    output: { write: (text: string) => notes.push(text) },
    runTests: async ({ rerun }) => {
      pins.push(rerun?.withoutMockPin === true);
      const report = reruns[pins.length - 1];
      return runOf(report === undefined ? {} : report());
    },
  });
  return {
    pinned: [...result.pinned],
    loadSensitive: [...result.loadSensitive],
    notes,
    pins,
  };
}

const NOTHING = { pinned: [], loadSensitive: [], notes: [], pins: [] };

function broken(): never {
  throw new Error('no runner');
}

afterEach(() => {
  vi.useRealTimers();
});

describe('the check of the restoreMocks pin', () => {
  it.each([
    ['the base snapshot', runOf(FAILING), testOptions({ projectRoot: '/p', snapshot: 'base' })],
    ['a runner that pins nothing', runOf(FAILING, 'Mocha'), OPTIONS],
    ['a report without results', runOf({}), OPTIONS],
    ['a failed file without a name', runOf({ testResults: [{ status: 'failed' }] }), OPTIONS],
  ])('reruns nothing for %s', async (_name, first, options) => {
    await expect(verdict(first, [], options)).resolves.toStrictEqual(NOTHING);
  });

  it('reruns nothing when too many files fail', async () => {
    const testResults = Array.from({ length: 21 }, (_value, index) => ({
      name: `${String(index)}.test.ts`,
      status: 'failed',
    }));

    await expect(verdict(runOf({ testResults }), [])).resolves.toStrictEqual({
      ...NOTHING,
      notes: [`${NOTE}21 test files fail, more than 20; not rerun\n`],
    });
  });

  it('gives up when the rerun with the pin does not finish', async () => {
    await expect(verdict(runOf(FAILING), [broken])).resolves.toStrictEqual({
      ...NOTHING,
      notes: [`${NOTE}the rerun with the pin did not finish: no runner\n`],
      pins: [false],
    });
  });

  it('blames no pin when the failing test passes with it', async () => {
    await expect(verdict(runOf(FAILING), [() => PASSING])).resolves.toStrictEqual({
      pinned: [],
      loadSensitive: ['a.test.ts > adds'],
      notes: [
        `${NOTE}the failing tests pass when rerun with the pin, so the failure is not caused by it\n`,
      ],
      pins: [false],
    });
  });

  it('blames the pin for a test that passes only without it', async () => {
    await expect(verdict(runOf(FAILING), [() => FAILING, () => PASSING])).resolves.toStrictEqual({
      pinned: ['a.test.ts > adds'],
      loadSensitive: [],
      notes: [],
      pins: [false, true],
    });
  });

  it('blames nothing when the rerun without the pin does not finish', async () => {
    await expect(verdict(runOf(FAILING), [() => FAILING, broken])).resolves.toStrictEqual({
      pinned: [],
      loadSensitive: [],
      notes: [`${NOTE}the rerun without the pin did not finish: no runner\n`],
      pins: [false, true],
    });
  });

  it('skips the unpinned rerun after a slow control rerun', async () => {
    vi.useFakeTimers({ toFake: ['Date'], now: 0 });
    const slow = (): TestReport => {
      vi.setSystemTime(5 * 60 * 1000 + 1);
      return FAILING;
    };

    await expect(verdict(runOf(FAILING), [slow])).resolves.toStrictEqual({
      pinned: [],
      loadSensitive: [],
      notes: [`${NOTE}the control rerun took too long; the unpinned rerun was skipped\n`],
      pins: [false],
    });
  });

  it('names a test by its title, then as unknown, and ignores a file without tests', async () => {
    const report: TestReport = {
      testResults: [
        {
          name: '/p/a.test.ts',
          status: 'failed',
          assertionResults: [{ status: 'failed', title: 'titled' }, { status: 'failed' }],
        },
        { name: '/p/b.test.ts', status: 'failed' },
      ],
    };

    const found = await verdict(runOf(report), [() => report, () => ({})]);
    const passing = await verdict(runOf(report), [
      () => ({
        testResults: [
          {
            name: '/p/a.test.ts',
            assertionResults: [{ status: 'passed', title: 'titled' }, { status: 'passed' }],
          },
        ],
      }),
    ]);

    expect([found.pinned, passing.loadSensitive]).toStrictEqual([
      [],
      ['a.test.ts > titled', 'a.test.ts > <unknown test>'],
    ]);
  });
});
