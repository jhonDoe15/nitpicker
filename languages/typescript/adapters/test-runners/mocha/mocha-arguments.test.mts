import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { RESTORE_SINON_PLUGIN, mochaArguments } from './mocha.mts';
import { testOptions } from '../test-support/test-options.mts';
import type { TestOptions } from '../typed/runner-types.mts';

const PRODUCER = 'languages/typescript/preset/test-console/runners/mocha-capture.config.mjs';
const UNIQUE_FILES = path.join(import.meta.dirname, 'mocha-files.config.mts');
const COMMAND = {
  arguments_: ['--reporter', 'dot', '--recursive'],
  nodeArguments: [],
  environment: {},
};

function argumentsFor(options: TestOptions, consoleEnabled: boolean): string[] {
  return mochaArguments(options, COMMAND, {
    testFiles: ['test/a.js'],
    mochaReportPath: '/p/out.json',
    consoleEnabled,
    retries: 2,
  });
}

const shared = (options: TestOptions, consoleEnabled = false): string[] => {
  const given = argumentsFor(options, consoleEnabled);
  const [first, plugin, third, unique, ...rest] = given.slice(1);
  expect([given[0], first, plugin, third, unique]).toStrictEqual([
    '--recursive',
    '--require',
    RESTORE_SINON_PLUGIN,
    '--require',
    UNIQUE_FILES,
  ]);
  return rest;
};

const TAIL = [
  ...['--reporter', 'json', '--reporter-option', 'output=/p/out.json'],
  ...['--timeout', '40000', '--retries', '2', '--no-bail', '--no-forbid-only'],
];

describe('the arguments of a Mocha run', () => {
  it('keeps the script options nitpicker does not set and adds its own', () => {
    expect(shared(testOptions({ projectRoot: '/p' }))).toStrictEqual([...TAIL, 'test/a.js']);
  });

  it('adds the console recorder and the name pattern of a rerun', () => {
    const options = testOptions({
      projectRoot: '/p',
      policyRoot: '/n',
      rerun: { files: [], namePattern: 'adds', withoutMockPin: false },
    });

    expect(shared(options, true)).toStrictEqual([
      '--require',
      path.join('/n', PRODUCER),
      ...TAIL,
      '--grep',
      'adds',
      'test/a.js',
    ]);
  });
});
