import { mkdirSync, symlinkSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { PACKAGE_ROOT } from '../../../../../../core/tooling/tool-resolution.mts';
import { HEAD_POLICY_ENV } from '../../../../../../shared/head-policy.mts';
import { scratchTrees } from '../../../../../../shared/test-support/scratch-trees.mts';
import { projectTestRunner } from '../../project-runner.mts';
import { mochaTestFiles } from '../mocha-test-files.mts';
import { runnerTestFileFacts } from '../runner-test-files.mts';
import { defaultTestFiles } from '../test-file-patterns.mts';

const tree = scratchTrees('nitpicker-runner-readers-');

afterEach(() => {
  vi.unstubAllEnvs();
});

function mochaFacts(files: Readonly<Record<string, string>>, tokens: readonly string[]) {
  const projectRoot = tree(files);
  mkdirSync(path.join(projectRoot, 'node_modules'), { recursive: true });
  symlinkSync(
    path.join(PACKAGE_ROOT, 'node_modules/mocha'),
    path.join(projectRoot, 'node_modules/mocha'),
    'dir',
  );
  const command = { environment: {}, nodeArguments: [], arguments_: tokens };
  return mochaTestFiles({ projectRoot, liveProjectRoot: projectRoot, command, timeoutMs: 30_000 });
}

describe('the Mocha test files', () => {
  it.each([
    ['a spec file that exists', ['checks/a.js'], ['checks/a.js']],
    ['a folder with one extension', ['--extension', 'ts', 'checks'], ['checks/*.ts']],
    [
      'a folder with two extensions',
      ['--extension', 'ts', '--extension', 'js', 'checks'],
      ['checks/*.{ts,js}'],
    ],
  ])('are read from %s', (_name, tokens, include) => {
    expect(mochaFacts({ 'checks/a.js': '' }, tokens).testFiles.include).toEqual(include);
  });

  it('take the default extensions when Mocha names none', () => {
    const projectRoot = tree({
      'checks/a.js': '',
      'node_modules/mocha/package.json': '{ "name": "mocha", "version": "11.0.0" }',
      'node_modules/mocha/lib/cli/options.cjs':
        "module.exports = { loadOptions: () => ({ _: ['checks'] }) };\n",
    });
    const command = { environment: {}, nodeArguments: [], arguments_: [] };
    const request = { projectRoot, liveProjectRoot: projectRoot, command, timeoutMs: 30_000 };

    expect(mochaTestFiles(request).testFiles.include).toEqual(['checks/*.{js,cjs,mjs}']);
  });
});

describe('the runner of the tests', () => {
  it('is the detected one when the head policy found several', () => {
    const tests = { runner: 'jest', detectedRunner: 'node', runnerAmbiguity: 'two runners' };
    const file = path.join(
      tree({ 'policy.json': JSON.stringify({ tools: { tests } }) }),
      'policy.json',
    );
    vi.stubEnv(HEAD_POLICY_ENV, file);

    expect(projectTestRunner({ projectRoot: tree({}) }).runner).toBe('node');
  });

  it('has no test file reader when nitpicker does not know it', () => {
    expect(() => runnerTestFileFacts(tree({}), { configured: 'tap' })).toThrow(
      new TypeError('Unknown test runner: tap'),
    );
  });

  it('has the Mocha defaults for a project that has no Mocha', () => {
    const projectRoot = tree({});
    const command = { environment: {}, nodeArguments: [], arguments_: [] };

    expect(
      mochaTestFiles({ projectRoot, liveProjectRoot: projectRoot, command, timeoutMs: 30_000 })
        .testFiles,
    ).toEqual(defaultTestFiles('mocha'));
  });
});
