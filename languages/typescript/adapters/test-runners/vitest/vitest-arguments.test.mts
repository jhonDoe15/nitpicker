import { describe, expect, it } from 'vitest';
import { vitestArguments, vitestEnvironment } from './vitest.mts';
import { applyVitestTimeouts } from './test-timeouts-setup.mts';
import { testOptions } from '../test-support/test-options.mts';
import type { TestOptions } from '../typed/runner-types.mts';

const PATHS = { configPath: '/p/config.ts', reportPath: '/p/report.json' };
const OTHER_PATHS = { setupPath: '/p/setup.mjs', detailsPath: '/p/details.json' };

function runArguments(
  options: TestOptions,
  configured: boolean,
  consoleProducer?: string,
): string[] {
  const given = vitestArguments(options, PATHS, { policy: {}, configured, consoleProducer });
  const [reporter] = given.splice(given.indexOf('json') + 4, 1);
  expect(reporter?.endsWith('vitest-failure-details.config.mjs')).toBe(true);
  return given;
}

const REPORT = ['--reporter', 'json', '--outputFile', '/p/report.json', '--reporter'];
const START = ['run', '--config', '/p/config.ts'];

describe('the arguments of a Vitest run', () => {
  it('runs with coverage and the default deadline', () => {
    expect(runArguments(testOptions({ policyRoot: '/n' }), false)).toStrictEqual([
      ...START,
      '--coverage',
      '--testTimeout',
      '40000',
      ...REPORT,
    ]);
  });

  it.each([
    [undefined, []],
    ['adds', ['--testNamePattern', 'adds']],
  ])('reruns the files one at a time with the name pattern %s', (namePattern, pattern) => {
    const options = testOptions({
      policyRoot: '/n',
      rerun: { files: ['/p/a.test.ts'], namePattern, withoutMockPin: true },
    });

    expect(runArguments(options, true, '/p/console.mjs')).toStrictEqual([
      ...START,
      '--maxWorkers=1',
      ...pattern,
      ...REPORT,
      '/p/a.test.ts',
      '--reporter',
      '/p/console.mjs',
    ]);
  });

  it('pins restoreMocks unless the rerun drops the pin, and passes configured deadlines', () => {
    const rerun = { files: [], withoutMockPin: true };
    const pinned = vitestEnvironment(testOptions({}), OTHER_PATHS, {
      policy: {},
      configured: false,
    });
    const free = vitestEnvironment(testOptions({ rerun }), OTHER_PATHS, {
      policy: {},
      configured: true,
    });

    expect([Object.values(pinned), Object.values(free).slice(1)]).toStrictEqual([
      ['1', '/p/details.json', '0'],
      [
        '/p/details.json',
        '1',
        '/p/setup.mjs',
        '{"language":"typescript","testTimeoutMs":40000,"testDeclarationCeilingMs":10000,"hookDeclarationCeilingMs":10000}',
      ],
    ]);
  });
});

describe('the deadlines Vitest applies to a test file', () => {
  it('reads the policy of a JavaScript project', () => {
    const settings: unknown[] = [];

    applyVitestTimeouts({ preset: 'javascript' }, { file: '/p/a.test.js', root: '/p' }, (given) =>
      settings.push(given),
    );

    expect(settings).toStrictEqual([{ testTimeout: 40_000 }]);
  });
});
