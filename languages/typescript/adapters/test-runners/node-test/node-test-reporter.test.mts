import path from 'node:path';
import { Readable } from 'node:stream';
import { describe, expect, it } from 'vitest';
import type { NodeTestReport, ReporterEvent } from './node-test-report-types.mts';
import nodeTestReporter from './node-test-reporter.mts';
import { fieldOf, parseJson } from '../../../../../shared/values/readers.mts';

const file = path.resolve('test/a.test.ts');

function isReport(value: unknown): value is NodeTestReport {
  return Array.isArray(fieldOf(value, 'testResults'));
}

async function reportFromEvents(events: readonly ReporterEvent[]): Promise<NodeTestReport> {
  const written = await Array.fromAsync(nodeTestReporter(Readable.from(events)));
  const report = parseJson(written.join(''));
  if (!isReport(report)) {
    throw new TypeError('the reporter wrote no report');
  }
  return report;
}

function event(
  type: string,
  name: string,
  nesting: number,
  details: object = {},
  extra: object = {},
): ReporterEvent {
  const data = { name, nesting, file, line: 3, column: 5, details, ...extra };
  return { type, data };
}

function failure(message: string): object {
  return {
    type: 'test',
    duration_ms: 2,
    error: { failureType: 'testCodeFailure', cause: { message } },
  };
}

describe('the node:test report', () => {
  it('names each test after its suites and keeps only the tests', async () => {
    const report = await reportFromEvents([
      event('test:pass', 'leaf', 2, { type: 'test', duration_ms: 1 }),
      event('test:pass', 'inner', 1, { type: 'suite' }),
      event('test:fail', 'breaks', 1, failure('expected 1 to be 2')),
      event('test:fail', 'outer', 0, {
        type: 'suite',
        error: { failureType: 'subtestsFailed' },
      }),
    ]);

    expect(report).toEqual({
      numTotalTests: 2,
      numFailedTests: 1,
      testResults: [
        {
          name: file,
          status: 'failed',
          message: '',
          assertionResults: [
            {
              fullName: 'outer inner leaf',
              title: 'leaf',
              status: 'passed',
              failureMessages: [],
              duration: 1,
              location: { line: 3, column: 5 },
            },
            {
              fullName: 'outer breaks',
              title: 'breaks',
              status: 'failed',
              failureMessages: ['expected 1 to be 2'],
              duration: 2,
              location: { line: 3, column: 5 },
            },
          ],
        },
      ],
    });
  });

  it('counts subtests instead of the test that holds them', async () => {
    const report = await reportFromEvents([
      event('test:pass', 'one', 1, { type: 'test' }),
      event('test:pass', 'holder', 0, { type: 'test' }),
      event('test:pass', 'skipped', 0, { type: 'test' }, { skip: true }),
    ]);

    expect(
      report.testResults[0]?.assertionResults.map(({ fullName, status }) => [fullName, status]),
    ).toEqual([
      ['holder one', 'passed'],
      ['skipped', 'pending'],
    ]);
  });

  it('reports a test file that could not load with the error it printed', async () => {
    const report = await reportFromEvents([
      {
        type: 'test:stderr',
        data: { file: 'test/a.test.ts', message: 'boot\nError: Cannot find package "x"\n' },
      },
      event('test:fail', 'test/a.test.ts', 0, failure('test failed')),
    ]);

    expect(report.numFailedTests).toBe(0);
    expect(report.testResults).toEqual([
      {
        name: file,
        status: 'failed',
        message:
          'Error: Cannot find package "x"\ntest failed\nboot\nError: Cannot find package "x"\n',
        assertionResults: [],
      },
    ]);
  });

  it('names the hook that failed for the tests a failing before hook cancelled', async () => {
    const cancelled = {
      type: 'test',
      error: {
        failureType: 'cancelledByParent',
        cause: { message: 'test did not finish before its parent and was cancelled' },
      },
    };
    const report = await reportFromEvents([
      event('test:fail', 'first', 1, cancelled),
      event('test:fail', 'second', 1, cancelled),
      event('test:fail', 'suite', 0, {
        type: 'suite',
        error: {
          failureType: 'hookFailed',
          message: 'failed running before hook',
          cause: { message: 'no database' },
        },
      }),
    ]);

    expect(
      report.testResults[0]?.assertionResults.map(({ fullName, status, failureMessages }) => [
        fullName,
        status,
        failureMessages,
      ]),
    ).toEqual([
      ['suite first', 'failed', ['failed running before hook: no database']],
      ['suite second', 'failed', ['failed running before hook: no database']],
    ]);
  });
});

function bare(type: string, name: string, nesting: number, extra: object = {}): ReporterEvent {
  const data = { name, nesting, file, line: 3, column: 5, ...extra };
  return { type, data };
}

async function messagesOf(events: readonly ReporterEvent[]): Promise<unknown[]> {
  const { testResults } = await reportFromEvents(events);
  return testResults.flatMap(({ assertionResults }) =>
    assertionResults.map(({ fullName, failureMessages }) => [fullName, ...failureMessages]),
  );
}

function failedWith(error: object): ReporterEvent {
  return event('test:fail', 'it', 0, { error });
}

describe('the message of a node:test failure', () => {
  const stacked = new Error('boom');
  const callable = Object.assign(() => {}, { message: 'from a function' });

  it.each([
    ['the stack of an Error cause', { cause: stacked }, String(stacked.stack)],
    ['the message of a function cause', { cause: callable }, 'from a function'],
    ['the message of the error', { message: 'plain' }, 'plain'],
    ['the cause as text', { cause: 'text cause' }, 'text cause'],
    ['the error as text', {}, '[object Object]'],
  ])('is %s', async (_name, error, expected) => {
    expect(await messagesOf([failedWith(error)])).toStrictEqual([['it', expected]]);
  });

  it('is failed when there is no error and no details', async () => {
    expect(await messagesOf([bare('test:fail', 'it', 0)])).toStrictEqual([['it', 'failed']]);
  });

  it.each([[JSON.parse('null')], [{ expected: 1 }]])(
    'carries no compared values for the cause %j',
    async (cause: unknown) => {
      const report = await reportFromEvents([failedWith({ cause })]);

      expect(
        Object.hasOwn(report.testResults[0]?.assertionResults[0] ?? {}, 'failureDetails'),
      ).toBe(false);
    },
  );
});

describe('the compared values of a node:test failure', () => {
  it('keeps what the assertion expected and received', async () => {
    const report = await reportFromEvents([failedWith({ cause: { expected: 1, actual: 2 } })]);

    expect(report.testResults[0]?.assertionResults[0]?.failureDetails).toStrictEqual([
      { expected: '1', actual: '2', formatted: true },
    ]);
  });
});

describe('the node:test report of unusual events', () => {
  it('ignores a passing file entry and an event without a file', async () => {
    expect(
      await reportFromEvents([
        event('test:pass', 'test/a.test.ts', 0),
        { type: 'test:pass', data: {} },
        { type: 'test:watch' },
      ]),
    ).toStrictEqual({
      numTotalTests: 0,
      numFailedTests: 0,
      testResults: [{ name: file, status: 'passed', message: '', assertionResults: [] }],
    });
  });

  it('drops a test that failed only through its subtests', async () => {
    expect(
      await messagesOf([
        event('test:pass', 'child', 1),
        event('test:fail', 'parent', 0, { error: { failureType: 'subtestsFailed' } }),
      ]),
    ).toStrictEqual([['parent child']]);
  });

  it('leaves a child that ran before a failing hook as it was', async () => {
    expect(
      await messagesOf([
        event('test:pass', 'ran', 1),
        event('test:fail', 'suite', 0, {
          type: 'suite',
          error: { failureType: 'hookFailed', message: 'after hook', cause: 'x' },
        }),
      ]),
    ).toStrictEqual([['suite ran']]);
  });
});
