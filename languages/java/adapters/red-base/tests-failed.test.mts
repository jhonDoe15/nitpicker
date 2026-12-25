import { chmodSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { collectJavaFindings } from '../java-diff.mts';
import {
  HEAD_TESTS_TOOL,
  isTestFailure,
  failingTestsUnlessStopped,
  testsFailedFinding,
  timedOutTests,
  withRootSourceRoots,
  withTestsFailures,
} from './tests-failed.mts';
import { linkSentence as linkSentenceUntyped } from '../../../../shared/messages/test-support/link-sentence.mts';
import { textOf } from '../../../../shared/values/readers.mts';
import type { JavaFinding } from '../typed/java-values.mts';

const linkSentence: (key: string) => string | undefined = linkSentenceUntyped;
type FakeGradle = { readonly root: string; readonly script: string };

const { temporaryRoot } = useGitFixtures();

function suiteOf(name: string): string {
  return `<testsuite name="shop.T"><testcase classname="shop.T" name="${name}"><failure message="no"/></testcase></testsuite>`;
}

function failingCall(root: string, modules: readonly string[]): string {
  const listed = modules.map((dir) => {
    const results = path.join(root, 'results', dir || 'root');
    mkdirSync(results, { recursive: true });
    writeFileSync(path.join(results, 'TEST-shop.T.xml'), suiteOf(`in_${dir || 'root'}`));
    return { dir, results: [results] };
  });
  return [
    'mkdir -p "$report"',
    `printf '%s' '${JSON.stringify(listed)}' > "$report/test-results.json"`,
    `echo 'FAILURE: Build failed' >&2`,
    'exit 1',
  ].join('\n');
}

function fakeGradle(
  failingModules: readonly (readonly string[])[],
  { firstCall }: { firstCall?: string } = {},
): FakeGradle & { calls: () => unknown[] } {
  const root = temporaryRoot('nitpicker-fake-gradle-');
  const log = path.join(root, 'calls.log');
  const script = path.join(root, 'gradle');
  const cases = [
    ...(firstCall === undefined ? [] : [`1)\n${firstCall}\n;;`]),
    ...failingModules.map(
      (modules, index) => `${String(index + 1)})\n${failingCall(root, modules)}\n;;`,
    ),
  ].join('\n');
  writeFileSync(
    script,
    `#!/bin/sh
echo "$@" >> '${log}'
for argument in "$@"; do
  case "$argument" in
    -Pnitpicker.reportDir=*) report="\${argument#-Pnitpicker.reportDir=}" ;;
  esac
done
case $(wc -l < '${log}' | tr -d ' ') in
${cases}
*) rm -rf '${root}/results'; echo 'Execution failed for task :compileJava' >&2; exit 1 ;;
esac
`,
  );
  chmodSync(script, 0o755);
  function calls(): unknown[] {
    return readFileSync(log, 'utf8')
      .trim()
      .split('\n')
      .map((line) => {
        const words = line.split(' ');
        return {
          continued: words.includes('--continue'),
          testsFailed: words.find((word) => word.startsWith('-Pnitpicker.testsFailed=')),
          ...(words.includes('-Pnitpicker.testsSkipped=true') ? { testsSkipped: true } : {}),
        };
      });
  }
  return { root, script, calls };
}

describe('isTestFailure', () => {
  it('is true only for an error that names failing tests', () => {
    const failure = Object.assign(new Error('red'), {
      failures: [{ module: '.', tests: ['shop.T.t: no'] }],
    });

    expect([
      isTestFailure(failure),
      isTestFailure(Object.assign(new Error('x'), { failures: [] })),
      isTestFailure(new Error('x')),
      isTestFailure(undefined),
    ]).toEqual([true, false, false, false]);
  });
});

describe('testsFailedFinding', () => {
  it('is a tool error of the preset that names the module and the failing tests', () => {
    expect(
      testsFailedFinding('kotlin', { module: 'core', tests: ['shop.T.a: no', 'shop.T.b: no'] }),
    ).toEqual({
      tool: 'kotlin',
      rule: 'tests-failed',
      path: '.',
      identity: 'tests-failed:core',
      message: `Tests fail on the base in core:\n  shop.T.a: no\n  shop.T.b: no\n${textOf(linkSentence('baseTestsFail'))}`,
      classification: 'tool-error',
      symbol: 'core',
    });
  });

  it('is a tool error of the tests on the head that says what was skipped, so the preset keeps its findings', () => {
    expect(
      testsFailedFinding(
        'java',
        { module: 'application', tests: ['shop.T.a: no'], details: [{ name: 'shop.T.a' }] },
        'head',
      ),
    ).toEqual({
      tool: HEAD_TESTS_TOOL,
      rule: 'tests-failed',
      path: '.',
      identity: 'tests-failed:application',
      message: [
        '1 test fails in application; coverage, CRAP and mutation were skipped there, the other checks ran. ' +
          'Fix the tests and rerun:',
        '  shop.T.a',
      ].join('\n'),
      classification: 'tool-error',
      symbol: 'application',
    });
  });

  it('does not split a surrogate pair where it cuts a long message', () => {
    const head = 'Tests fail on the base in core:\n  ';
    const before = 'a'.repeat(3999 - head.length);

    const { message } = testsFailedFinding('java', {
      module: 'core',
      tests: [`${before}\u{1F600}tail`],
    });

    expect(message.split('...')[0]).toBe(`${head}${before}`);
  });

  it.each([
    ['base', 'java', ' on the base'],
    ['head', HEAD_TESTS_TOOL, ''],
  ] as const)(
    'is a tests-timed-out error of the whole build on the %s',
    (snapshot, tool, where) => {
      const failure = { module: '.', tests: [], timedOut: { build: 'Maven', minutes: 15 } };

      expect([
        testsFailedFinding('java', failure, snapshot),
        withRootSourceRoots([failure], [{ dir: '', manifest: { sourceRoots: ['src'] } }]),
      ]).toEqual([
        {
          tool,
          rule: 'tests-timed-out',
          path: '.',
          identity: 'tests-timed-out',
          message:
            `Maven did not finish the tests, coverage and mutation testing${where} within 15 minutes, ` +
            'so they were skipped and the other checks ran without them. ' +
            'Set NITPICKER_MAVEN_TIMEOUT_MINUTES to give each Maven command more time',
          classification: 'tool-error',
          symbol: '.',
        },
        [failure],
      ]);
    },
  );

  it('words the root project without a module and cuts a long message', () => {
    const finding = testsFailedFinding('java', { module: '.', tests: ['x'.repeat(5000)] });

    const [cut, link] = textOf(finding.message).split('\n').slice(1);

    expect([finding.identity, finding['symbol'], cut?.length, link]).toEqual([
      'tests-failed',
      '.',
      4003 - 'Tests fail on the base:\n'.length,
      linkSentence('baseTestsFail'),
    ]);
    expect(textOf(finding.message).startsWith('Tests fail on the base:\n  xxx')).toBe(true);
  });
});

describe('collectJavaFindings on a failing Gradle build', () => {
  function collect(fake: FakeGradle, snapshot: string): readonly JavaFinding[] {
    return collectJavaFindings(fake.root, {
      gradle: fake.script,
      policy: { preset: 'java', snapshot },
    });
  }

  it('runs the failed base again without the tests of the failing modules, after letting every module run', () => {
    const fake = fakeGradle([['core', 'api']]);

    expect(() => collect(fake, 'base')).toThrow('Execution failed for task :compileJava');
    expect(fake.calls()).toEqual([
      { continued: true, testsFailed: undefined },
      { continued: true, testsFailed: '-Pnitpicker.testsFailed=core,api' },
    ]);
  });

  it('runs a failed head again without the tests of the failing modules too', () => {
    const fake = fakeGradle([['core']]);

    expect(() => collect(fake, 'head')).toThrow('Execution failed for task :compileJava');
    expect(fake.calls()).toEqual([
      { continued: true, testsFailed: undefined },
      { continued: true, testsFailed: '-Pnitpicker.testsFailed=core' },
    ]);
  });

  it.each(['base', 'head'])(
    'runs a %s that timed out again without any test, coverage or mutation',
    (snapshot) => {
      const fake = fakeGradle([], { firstCall: 'sleep 5' });

      expect(() =>
        collectJavaFindings(fake.root, {
          gradle: fake.script,
          policy: { preset: 'java', snapshot },
          budget: { commandTimeoutMs: 300 },
        }),
      ).toThrow('Execution failed for task :compileJava');
      expect(fake.calls()).toEqual([
        { continued: true, testsFailed: undefined },
        { continued: true, testsFailed: undefined, testsSkipped: true },
      ]);
    },
  );

  it('does not rerun a quick run that timed out', () => {
    const fake = fakeGradle([], { firstCall: 'sleep 5' });

    expect(() =>
      collectJavaFindings(fake.root, {
        gradle: fake.script,
        policy: { preset: 'java', snapshot: 'head', quick: true },
        budget: { commandTimeoutMs: 300 },
      }),
    ).toThrow('Gradle did not finish');
    expect(fake.calls()).toHaveLength(1);
  });

  it('does not rerun a base that failed without a failing test', () => {
    const fake = fakeGradle([]);

    expect(() => collect(fake, 'base')).toThrow('Execution failed for task :compileJava');
    expect(fake.calls()).toEqual([{ continued: true, testsFailed: undefined }]);
  });
});

describe('failingTestsUnlessStopped', () => {
  function failureOf(...modules: string[]): Error {
    return Object.assign(new Error('red'), {
      failures: modules.map((module) => ({ module, tests: [`${module}.T.t: no`] })),
    });
  }

  function runner(...errors: Error[]): {
    run: (root: string, options: { testsFailedModules: readonly string[] }) => void;
    calls: (readonly string[])[];
  } {
    const calls: (readonly string[])[] = [];
    function run(_root: string, options: { testsFailedModules: readonly string[] }): void {
      calls.push(options.testsFailedModules);
      const error = errors[calls.length - 1];
      if (error !== undefined) {
        throw error;
      }
    }
    return { run, calls };
  }

  it('runs once and notes nothing when the build passes', () => {
    const { run, calls } = runner();

    expect([
      failingTestsUnlessStopped({
        run,
        projectRoot: '/p',
        options: { policy: { snapshot: 'base' } },
      }),
      calls,
    ]).toEqual([[], [[]]]);
  });

  it('reruns a red base without the tests of the failing modules and returns their failures', () => {
    const { run, calls } = runner(failureOf('core', 'api'));

    expect([
      failingTestsUnlessStopped({
        run,
        projectRoot: '/p',
        options: { policy: { snapshot: 'base' } },
      }),
      calls,
    ]).toEqual([
      [
        { module: 'core', tests: ['core.T.t: no'] },
        { module: 'api', tests: ['api.T.t: no'] },
      ],
      [[], ['core', 'api']],
    ]);
  });

  it('keeps the failing tests when the rerun is stopped at its deadline', () => {
    const deadline = Object.assign(new Error('stopped'), {
      timedOut: { build: 'Gradle', minutes: 9 },
    });
    const { run } = runner(failureOf('core'), deadline);
    const noted: unknown[] = [];
    const stopped = (error: unknown): boolean => noted.push(error) > 0;

    expect(
      failingTestsUnlessStopped({
        run,
        projectRoot: '/p',
        options: { policy: { snapshot: 'base' } },
        stopped,
      }),
    ).toEqual([{ module: 'core', tests: ['core.T.t: no'] }]);
    expect(noted).toEqual([deadline]);
  });

  it('fails when the rerun fails too', () => {
    const second = new Error('compile');
    const { run } = runner(failureOf('core'), second);

    expect(() =>
      failingTestsUnlessStopped({
        run,
        projectRoot: '/p',
        options: { policy: { snapshot: 'base' } },
      }),
    ).toThrow(second);
  });

  it('reruns a timed-out build with every test skipped and notes the timeout', () => {
    const timedOut = { build: 'Gradle', minutes: 15 };
    const calls: (readonly [readonly string[], boolean])[] = [];
    function run(
      _root: string,
      options: { testsFailedModules: readonly string[]; testsSkipped: boolean },
    ): void {
      calls.push([options.testsFailedModules, options.testsSkipped]);
      if (calls.length === 1) {
        throw Object.assign(new Error('slow'), { timedOut });
      }
    }

    expect([
      failingTestsUnlessStopped({
        run,
        projectRoot: '/p',
        options: { policy: { snapshot: 'head' } },
      }),
      calls,
    ]).toEqual([
      [{ module: '.', tests: [], timedOut }],
      [
        [[], false],
        [[], true],
      ],
    ]);
  });

  it('lets a quick build that timed out fail', () => {
    const slow = Object.assign(new Error('slow'), { timedOut: { build: 'Gradle', minutes: 15 } });
    const { run, calls } = runner(slow);

    expect(() =>
      failingTestsUnlessStopped({ run, projectRoot: '/p', options: { policy: { quick: true } } }),
    ).toThrow(slow);
    expect(calls).toEqual([[]]);
  });

  it('reruns once more without the tests of a module that failed only in the rerun', () => {
    const { run, calls } = runner(failureOf('core'), failureOf('api'));

    expect([
      failingTestsUnlessStopped({
        run,
        projectRoot: '/p',
        options: { policy: { snapshot: 'head' } },
      }),
      calls,
    ]).toEqual([
      [
        { module: 'core', tests: ['core.T.t: no'] },
        { module: 'api', tests: ['api.T.t: no'] },
      ],
      [[], ['core'], ['core', 'api']],
    ]);
  });

  it('reruns a red head the same way', () => {
    const { run, calls } = runner(failureOf('core'));

    expect([
      failingTestsUnlessStopped({
        run,
        projectRoot: '/p',
        options: { policy: { snapshot: 'head' } },
      }),
      calls,
    ]).toEqual([[{ module: 'core', tests: ['core.T.t: no'] }], [[], ['core']]]);
  });
});

describe('withTestsFailures', () => {
  it('adds a tool error for each failing module, or nothing when none failed', () => {
    const findings: JavaFinding[] = [{ tool: 'pmd', rule: 'x', path: '.' }];
    const failures = [
      { module: '.', tests: ['a: no'] },
      { module: 'core', tests: ['b: no'] },
    ];

    expect([
      withTestsFailures(findings, { preset: 'java' }),
      withTestsFailures(findings, { preset: 'java', failures }).map(
        ({ rule, symbol }) => `${rule} ${textOf(symbol)}`,
      ),
    ]).toEqual([findings, ['x undefined', 'tests-failed .', 'tests-failed core']]);
    const head = withTestsFailures(findings, { preset: 'java', failures, snapshot: 'head' });

    expect(head.map(({ tool }) => tool)).toEqual(['pmd', HEAD_TESTS_TOOL, HEAD_TESTS_TOOL]);
  });
});

describe('the scope of a failing root project', () => {
  const modules = [
    { dir: '', manifest: { sourceRoots: ['src/main/java'], testSourceRoots: ['src/test/java'] } },
    { dir: 'api', manifest: { sourceRoots: ['api/src/main/java'] } },
  ];

  it('is the root project own source directories, not the whole build', () => {
    const failures = withRootSourceRoots(
      [
        { module: '.', tests: ['a: no'] },
        { module: 'api', tests: ['b: no'] },
      ],
      modules,
    );

    expect(failures.map((failure) => testsFailedFinding('java', failure)['symbol'])).toEqual([
      'src/main/java,src/test/java',
      'api',
    ]);
  });

  it('falls back to the whole analyzer when the root declares no source directory', () => {
    const failures = withRootSourceRoots(
      [{ module: '.', tests: ['a: no'] }],
      [{ dir: '', manifest: {} }],
    );

    expect(failures.map((failure) => testsFailedFinding('java', failure)['symbol'])).toEqual(['.']);
  });
});

describe('the failures a build recorded', () => {
  it('keep the roots they name, and count no minutes for a timeout that names none', () => {
    const [named] = withRootSourceRoots([{ module: 'core', tests: [], roots: ['src'] }], []);

    expect([named?.roots, timedOutTests({ build: 'Gradle' }).timedOut]).toEqual([
      ['src'],
      { build: 'Gradle', minutes: 0 },
    ]);
  });
});
