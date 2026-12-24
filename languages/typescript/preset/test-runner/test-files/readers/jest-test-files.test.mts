import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../../shared/test-support/scratch-trees.mts';
import { jestTestFiles } from '../jest-test-files.mts';

const tree = scratchTrees('nitpicker-jest-test-files-');

const SHOW_CONFIG = [
  "const { readFileSync } = require('node:fs');",
  "const shown = readFileSync('shown.json', 'utf8').replaceAll('ROOT', process.cwd());",
  'process.stdout.write(JSON.stringify(JSON.parse(shown), null, 2));',
  '',
].join('\n');

function testFilesOf(configs: readonly object[]) {
  const projectRoot = tree({
    'shown.json': JSON.stringify({ configs }),
    'node_modules/jest/package.json': '{ "name": "jest" }',
    'node_modules/jest/bin/jest.js': SHOW_CONFIG,
  });
  const command = { environment: {}, nodeArguments: [], arguments_: [] };
  return jestTestFiles({ projectRoot, liveProjectRoot: projectRoot, command, timeoutMs: 30_000 });
}

const NOTHING = { include: [], exclude: [], includeRegexes: [], excludeRegexes: [] };

describe('the test files Jest shows', () => {
  it('are the Jest defaults when it shows no config', () => {
    expect(testFilesOf([]).testFiles.excludeRegexes).toEqual(['/node_modules/']);
  });

  it('take the whole project as the root when the config names none', () => {
    const { testFiles } = testFilesOf([{ testMatch: ['**/*.spec.js'], testRegex: ['^ROOT/spec'] }]);

    expect([testFiles.include, testFiles.includeRegexes]).toEqual([['**/*.spec.js'], ['^/spec']]);
  });

  it('are limited to the roots inside the project', () => {
    const { testFiles } = testFilesOf([
      {
        rootDir: 'ROOT/web',
        roots: ['ROOT/web/src', 'ROOT/..'],
        testMatch: [
          'ROOT/web/src/a.test.js',
          'ROOT/other/b.test.js',
          'ROOT/web/src',
          'ROOT/web/*/c.js',
        ],
        testRegex: ['^ROOT/web/x'],
        runner: 'ROOT/node_modules/jest-light-runner/index.js',
      },
    ]);

    expect([testFiles.include, testFiles.includeRegexes]).toEqual([
      ['web/src/a.test.js', 'web/src', 'web/*/c.js'],
      ['^(?=/web/src/)[\\s\\S]*?(?:^/web/x)'],
    ]);
  });

  it('ignore a project that another runner runs', () => {
    const { testFiles } = testFilesOf([
      { testMatch: ['**/*.js'], runner: 'ROOT/node_modules/jest-runner-eslint/index.js' },
    ]);

    expect(testFiles).toEqual(NOTHING);
  });
});
