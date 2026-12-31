import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { loadInChild, loaderArguments, readConfigObject } from './config-module.mts';
import { readStrykerProjectConfig, strykerProjectFile } from './stryker-project-config.mts';
import { useTemporaryProjects } from '../test-support/temporary-projects.mts';

const { projectWith } = useTemporaryProjects('nitpicker-config-module-');

describe('loading a project config module', () => {
  it('ignores what the config prints while it loads', () => {
    const root = projectWith({
      'stryker.config.mjs': [
        'console.log(\'NITPICKER_PROJECT_CONFIG_RESULT {"value":{"concurrency":99}}\');',
        "console.log('noise');",
        'export default { concurrency: 2 };',
      ].join('\n'),
    });

    expect(readConfigObject(root, 'stryker.config.mjs')).toEqual({ concurrency: 2 });
  });

  it('explains a config that ends the process', () => {
    const root = projectWith({ 'stryker.config.mjs': 'process.exit(0);' });

    expect(() => readConfigObject(root, 'stryker.config.mjs')).toThrow(
      'stryker.config.mjs could not be loaded: it ended the process with exit code 0',
    );
  });

  it('explains a config that is ended by a signal', () => {
    const root = projectWith({
      'stryker.config.mjs': "process.kill(process.pid, 'SIGTERM');\nawait new Promise(() => {});",
    });

    expect(() => readConfigObject(root, 'stryker.config.mjs')).toThrow(
      'stryker.config.mjs could not be loaded: it ended the process with SIGTERM',
    );
  });

  it('explains a child process that cannot start', () => {
    const root = projectWith({});

    expect(() =>
      loadInChild({
        script: '',
        args: [],
        name: 'stryker.config.mjs',
        projectRoot: `${root}/missing-folder`,
      }),
    ).toThrow(`stryker.config.mjs could not be loaded: spawnSync ${process.execPath} ENOENT`);
  });

  it('stops a config that does not finish loading', () => {
    const root = projectWith({ 'stryker.config.mjs': 'while (true) {}' });

    expect(() => readConfigObject(root, 'stryker.config.mjs', 500)).toThrow(
      'stryker.config.mjs did not finish loading within 0.5 s',
    );
  });

  it('loads a config that prints a lot to both output streams', () => {
    const root = projectWith({
      'stryker.config.mjs': [
        'const line = "x".repeat(100_000);',
        'for (let index = 0; index < 200; index += 1) {',
        '  console.log(line);',
        '  console.error(line);',
        '}',
        'export default { concurrency: 3 };',
      ].join('\n'),
    });

    expect(readConfigObject(root, 'stryker.config.mjs')).toEqual({ concurrency: 3 });
  });

  it('stops a config that returns too much', () => {
    const root = projectWith({
      'stryker.config.mjs': 'export default { plugins: Array(120).fill("x".repeat(100_000)) };',
    });

    expect(() => readConfigObject(root, 'stryker.config.mjs')).toThrow(
      'stryker.config.mjs returned more than 10 MB of config',
    );
  });

  it('explains a config that crashes after it starts loading', () => {
    const root = projectWith({
      'stryker.config.mjs': [
        'setTimeout(() => { throw new Error("late"); }, 0);',
        'await new Promise(() => setInterval(() => undefined, 1000));',
      ].join('\n'),
    });

    expect(() => readConfigObject(root, 'stryker.config.mjs')).toThrow(
      'stryker.config.mjs could not be loaded: it ended the process with exit code 1',
    );
  });

  it('does not hand the host CI output file to the config', () => {
    const root = projectWith({
      'stryker.config.mjs':
        'export default { concurrency: process.env.GITHUB_STEP_SUMMARY ? 2 : 1 };',
    });
    const previous = process.env['GITHUB_STEP_SUMMARY'];
    process.env['GITHUB_STEP_SUMMARY'] = '/tmp/summary.md';
    try {
      expect(readConfigObject(root, 'stryker.config.mjs')).toEqual({ concurrency: 1 });
    } finally {
      if (previous === undefined) {
        delete process.env['GITHUB_STEP_SUMMARY'];
      } else {
        process.env['GITHUB_STEP_SUMMARY'] = previous;
      }
    }
  });

  it('skips a directory named like a Stryker config', () => {
    const root = projectWith({
      'stryker.config.mjs/notes.txt': 'x',
      '.stryker.conf.json': '{"concurrency": 4}',
    });

    expect(strykerProjectFile(root)).toBe('.stryker.conf.json');
    expect(readStrykerProjectConfig(root)).toEqual({ concurrency: 4 });
    expect(strykerProjectFile(projectWith({ 'stryker.conf.json/a': 'x' }))).toBeUndefined();
  });
});

describe('the arguments of the loader child', () => {
  const load = { script: 'report({ value: 1 });', args: ['first'] };

  it('passes the script to Node.js to evaluate', () => {
    expect(loaderArguments(load, '/results', {})).toEqual([
      '--no-warnings',
      '--input-type=module',
      '--eval',
      load.script,
      path.join('/results', 'result.json'),
      'first',
    ]);
  });

  it('writes the script to a module of a folder with a manifest for Deno', () => {
    const root = projectWith({});

    expect(loaderArguments(load, root, { deno: '2.9.6' })).toEqual([
      '--no-warnings',
      path.join(root, 'loader.mjs'),
      path.join(root, 'result.json'),
      'first',
    ]);
    expect(readFileSync(path.join(root, 'loader.mjs'), 'utf8')).toBe(load.script);
    expect(readFileSync(path.join(root, 'package.json'), 'utf8')).toBe('{"type":"module"}');
  });
});
