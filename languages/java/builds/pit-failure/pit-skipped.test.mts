import type { SpawnResult, JavaFinding } from '../../adapters/typed/java-values.mts';
import type { PitHistory } from '../pit-history/pit-history.mts';
import { mavenModule } from '../../maven/test-support/maven-module.mts';
import { existsSync, mkdirSync, readFileSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { runPit } from '../../maven/pit/maven-pit.mts';
import { pitFailureFindings } from './pit-failure.mts';
import {
  pitSkippedFindings,
  unmutatedFailures,
  unmutatedSummary,
  writeSkippedTests,
} from './pit-skipped.mts';
import { baseRetryStopped, writeRetryStopped } from './retry-stopped.mts';

const roots: string[] = [];

function pitLine(testClass: string, method: string): string {
  return (
    `PIT >> SEVERE : Description [testClass=org.jsoup.helper.${testClass}, ` +
    `name=[engine:junit-jupiter]/[class:org.jsoup.helper.${testClass}]/[method:${method}()]] ` +
    'did not pass without mutation.'
  );
}

function failingOutput(count: number, testClass = 'HttpClientExecutorTest') {
  const lines = Array.from({ length: count }, (_, index) =>
    pitLine(testClass, `case${String(index)}`),
  );
  return `Running\n${lines.join('\n')}\nat org.pitest.Main\n`;
}

function moduleTree() {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-pit-skipped-'));
  roots.push(root);
  for (const file of ['classes/demo/A.class', 'test-classes/demo/ATest.class']) {
    mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    writeFileSync(path.join(root, file), '');
  }
  const module = mavenModule({
    basedir: root,
    outputDirectory: path.join(root, 'classes'),
    testOutputDirectory: path.join(root, 'test-classes'),
  });
  return { root, module };
}

function runWith(
  results: readonly (SpawnResult | (() => SpawnResult))[],
  deadline?: number,
  {
    tree = moduleTree(),
    history,
  }: { tree?: ReturnType<typeof moduleTree>; history?: PitHistory } = {},
): { root: string; calls: [string][]; timeouts: unknown[] } {
  const { root, module } = tree;
  const calls: [string][] = [];
  const timeouts: unknown[] = [];
  runPit({
    module,
    reportDir: root,
    tools: { pit: [] },
    configs: {},
    classpaths: { testRuntime: [] },
    isArchunit: () => false,
    spawn: (_java, args, options) => {
      calls.push([readFileSync((args[0] ?? '').slice(1), 'utf8')]);
      timeouts.push(options.timeout);
      const result = results[Math.min(calls.length, results.length) - 1] ?? PASSED;
      return typeof result === 'function' ? result() : result;
    },
    timeoutMs: 15 * 60_000,
    deadline,
    history,
  });
  return { root, calls, timeouts };
}

const FAILED = { status: 1, stdout: failingOutput(15), stderr: '' };
const PASSED = { status: 0, stdout: '', stderr: '' };

afterEach(() => {
  vi.useRealTimers();
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

const SUMMARY_15 =
  "15 tests in HttpClientExecutorTest did not pass without mutation under PIT; they pass under the build's test task";
const SEE_TROUBLESHOOTING =
  'See https://github.com/jhonDoe15/nitpicker/blob/main/docs/troubleshooting.md#pit-fails-or-times-out';

function skippedNotice(count: number, symbol: string): JavaFinding {
  return {
    tool: 'pit',
    rule: 'pit-skipped-tests',
    path: '.',
    identity: `pit-skipped-tests:${symbol}`,
    symbol,
    message:
      `${String(count)} tests in HttpClientExecutorTest did not pass without mutation under PIT; ` +
      "they pass under the build's test task. PIT ran again without them " +
      '(HttpClientExecutorTest.case0(), HttpClientExecutorTest.case1(), HttpClientExecutorTest.case2(), ' +
      `HttpClientExecutorTest.case3(), HttpClientExecutorTest.case4() and ${String(count - 5)} more), ` +
      'so the mutation findings come from the remaining tests, ' +
      'and mutants only the skipped tests would kill may count as surviving',
    classification: 'descriptive',
  };
}

function pitFailure(message: string, separator = '. '): JavaFinding {
  return {
    tool: 'pit',
    rule: 'pit-failure',
    path: '.',
    identity: 'pit-failure:.',
    symbol: '.',
    message: `${message}${separator}${SEE_TROUBLESHOOTING}`,
    classification: 'tool-error',
  };
}

describe('the tests that do not pass without mutation', () => {
  it('are named once, with a one-line summary', () => {
    const tests = unmutatedFailures(failingOutput(15) + failingOutput(1, 'OtherTest'));

    expect(tests).toHaveLength(16);
    expect(tests[0]?.label).toBe('HttpClientExecutorTest.case0()');
    expect([
      unmutatedSummary(tests.slice(0, 15)),
      unmutatedSummary(tests),
      unmutatedSummary(tests.slice(0, 1)),
    ]).toEqual([
      SUMMARY_15,
      '16 tests in 2 test classes (HttpClientExecutorTest, OtherTest) did not pass without mutation ' +
        "under PIT; they pass under the build's test task",
      "1 test in HttpClientExecutorTest did not pass without mutation under PIT; it passes under the build's test task",
    ]);
  });
});

describe('PIT on Maven when tests fail without mutation', () => {
  it('runs again with --skipFailingTests and reports a notice that names the skipped tests', () => {
    const { root, calls } = runWith([FAILED, PASSED]);

    expect(calls.map(([args]) => args.includes('--skipFailingTests'))).toEqual([false, true]);
    expect(existsSync(path.join(root, 'pit', 'mutations.xml'))).toBe(true);
    expect(pitFailureFindings(root)).toEqual([]);
    expect(pitSkippedFindings(root, 'shop')).toEqual([skippedNotice(15, 'shop')]);
  });

  it('finds every failing test behind a long stack trace on stderr', () => {
    const trace = Array.from({ length: 60 }, (_, index) => `\tat Frame${String(index)}`).join('\n');
    const { root, calls } = runWith([
      { status: 1, stdout: failingOutput(45), stderr: trace },
      PASSED,
    ]);

    expect([calls.length, pitSkippedFindings(root)]).toEqual([2, [skippedNotice(45, '.')]]);
  });

  it('keeps the pit-failure error, led by the summary, when the second run fails too', () => {
    const { root, calls } = runWith([FAILED, { status: 1, stdout: 'second\n', stderr: '' }]);

    expect(calls).toHaveLength(2);
    expect(pitSkippedFindings(root)).toEqual([]);
    expect(pitFailureFindings(root)).toEqual([
      pitFailure(`${SUMMARY_15}. PIT failed with exit code 1: second`),
    ]);
  });

  it('does not run again after another kind of failure', () => {
    const { root, calls } = runWith([{ status: 1, stdout: 'boom\n', stderr: '' }]);

    expect(calls).toHaveLength(1);
    expect(pitFailureFindings(root)).toEqual([pitFailure('PIT failed with exit code 1: boom')]);
  });

  it('does not run again with less than a minute left, and keeps the first failure', () => {
    vi.useFakeTimers();
    vi.setSystemTime(0);
    const slow = () => {
      vi.advanceTimersByTime(40_000);
      return FAILED;
    };

    const { root, calls } = runWith([slow, PASSED], 90_000);

    expect(calls).toHaveLength(1);
    expect(pitSkippedFindings(root)).toEqual([]);
    expect(pitFailureFindings(root)).toEqual([
      pitFailure(`${SUMMARY_15}. PIT failed with exit code 1: ${FAILED.stdout.trimEnd()}`, '\n'),
    ]);
  });

  it("gives the second run only what is left of the first run's time limit", () => {
    vi.useFakeTimers();
    vi.setSystemTime(0);
    const slow = () => {
      vi.advanceTimersByTime(4 * 60_000);
      return FAILED;
    };

    const { timeouts } = runWith([slow, PASSED]);

    expect(timeouts).toEqual([15 * 60_000, 11 * 60_000]);
  });

  it('does not run again on the head when the run without the same tests ran out of time on the base', () => {
    vi.useFakeTimers();
    vi.setSystemTime(0);
    const stopped = () => {
      vi.advanceTimersByTime(15 * 60_000);
      return {
        status: 1,
        stdout: '',
        stderr: '',
        error: Object.assign(new Error('t'), { code: 'ETIMEDOUT' }),
      };
    };
    const base = runWith([FAILED, stopped]);
    vi.setSystemTime(0);
    const head = moduleTree();
    const history = { snapshot: 'head', baselineRoot: base.root, projectRoot: head.root };

    const { root, calls } = runWith([FAILED, PASSED], undefined, { tree: head, history });

    expect(existsSync(path.join(base.root, 'pit', 'retry-stopped.txt'))).toBe(true);
    expect(calls).toHaveLength(1);
    expect(pitFailureFindings(root)[0]?.message).toBe(
      '15 tests in HttpClientExecutorTest did not pass without mutation under PIT; ' +
        "they pass under the build's test task. " +
        'PIT did not run again without them: the same test classes failed on the base, where PIT without them ' +
        'did not finish in time. Set NITPICKER_MAVEN_TIMEOUT_MINUTES to give PIT more time. ' +
        'See https://github.com/jhonDoe15/nitpicker/blob/main/docs/troubleshooting.md#pit-fails-or-times-out',
    );
  });

  it('runs again on the head when other test classes failed on the base', () => {
    const base = runWith([{ status: 1, stdout: failingOutput(2, 'OtherTest'), stderr: '' }]);
    writeFileSync(path.join(base.root, 'pit', 'retry-stopped.txt'), failingOutput(2, 'OtherTest'));
    const head = moduleTree();
    const history = { snapshot: 'head', baselineRoot: base.root, projectRoot: head.root };

    const { calls } = runWith([FAILED, PASSED], undefined, { tree: head, history });

    expect(calls).toHaveLength(2);
  });
});

describe('the unmutated failures a PIT run leaves', () => {
  it('names a test without a JUnit method by the name PIT printed', () => {
    const line = 'testClass=demo.ATest, name=adds(demo.ATest)] did not pass without mutation';

    expect(unmutatedFailures(line)).toEqual([
      { testClass: 'demo.ATest', label: 'ATest.adds(demo.ATest)' },
    ]);
  });

  it('writes no skipped tests when the run had no unmutated failure', () => {
    const { root } = moduleTree();

    writeSkippedTests(root);

    expect(pitSkippedFindings(root)).toEqual([]);
    expect(existsSync(path.join(root, 'skipped-tests.txt'))).toBe(false);
  });

  it('takes no base run for a module whose report lies outside the project', () => {
    const { root } = moduleTree();
    const history = { snapshot: 'head', baselineRoot: root, projectRoot: path.join(root, 'app') };
    writeRetryStopped(root, failingOutput(1));

    expect(baseRetryStopped(path.join(root, 'elsewhere'), history, failingOutput(1))).toBe(false);
  });
});
