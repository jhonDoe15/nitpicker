import { describe, expect, it } from 'vitest';
import { modeArguments, mustCoverSources } from './jest.mts';
import { testOptions } from '../test-support/test-options.mts';
import type { RunnerCommand, TestOptions, TestReport, TestRun } from '../typed/runner-types.mts';

const COMMAND: RunnerCommand = {
  arguments_: ['test/a.test.js'],
  nodeArguments: [],
  environment: {},
};

function rerun(namePattern: string | undefined): TestOptions {
  return testOptions({
    projectRoot: '/p',
    rerun: {
      files: ['/p/test/a.test.js', '/p/test/b.test.js'],
      namePattern,
      withoutMockPin: false,
    },
  });
}

function runOf(report: TestReport, failed = false): TestRun {
  return { failed, report, result: { status: 0, stdout: '', stderr: '' }, runnerName: 'Jest' };
}

describe('the arguments of a Jest rerun', () => {
  it('runs the rerun files the script does not already name, without coverage', () => {
    expect(modeArguments(rerun(undefined), COMMAND, '/p')).toStrictEqual([
      '--coverage=false',
      '--runTestsByPath',
      '/p/test/b.test.js',
    ]);
  });

  it('keeps the name pattern of the rerun', () => {
    expect(modeArguments(rerun('adds'), COMMAND, '/p')).toStrictEqual([
      '--coverage=false',
      '--testNamePattern',
      'adds',
      '--runTestsByPath',
      '/p/test/b.test.js',
    ]);
  });
});

describe('whether a Jest run must have covered the sources', () => {
  it.each([
    ['a passing run with tests', runOf({ numTotalTests: 1 }), testOptions({}), true],
    ['a report without a test count', runOf({}), testOptions({}), false],
    ['a failed run', runOf({ numTotalTests: 1 }, true), testOptions({}), false],
    ['a rerun', runOf({ numTotalTests: 1 }), rerun(undefined), false],
  ])('answers for %s', (_name, run, options, expected) => {
    expect(mustCoverSources(options, run)).toBe(expected);
  });
});
