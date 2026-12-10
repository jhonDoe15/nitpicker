import { existsSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { fieldOf, listOf, parseJson } from '../../../../../shared/values/readers.mts';
import { answerOf, commandLinePass, lintThroughWorker } from './client.mts';
import { isAlive, replyPath, workerPid, writeAtomically } from '../worker-files.mts';

const scratchTree = scratchTrees('nitpicker-lint-worker-');

function project(files: Readonly<Record<string, string>>) {
  const root = scratchTree(files);
  const directory = path.join(root, 'worker');
  mkdirSync(directory);
  return { root, directory };
}

function lint(
  { root, directory }: { readonly root: string; readonly directory: string },
  files: readonly string[],
) {
  return lintThroughWorker({
    directory,
    configPath: path.join(root, 'eslint.config.mjs'),
    files,
    cwd: root,
    owner: process.pid,
    environment: { ...process.env, NITPICKER_ENGINE: 'off' },
  });
}

function ruleIdsOf(stdout: string): readonly (readonly unknown[])[] {
  return listOf(parseJson(stdout)).map((result) =>
    listOf(fieldOf(result, 'messages')).map((message) => fieldOf(message, 'ruleId')),
  );
}

const CONFIG = "export default [{ files: ['**/*.js'], rules: { 'no-var': 'error' } }];\n";

describe('the ESLint fix worker', () => {
  it('answers each pass from one long-lived process and stops when its directory goes', async () => {
    const worker = project({
      'eslint.config.mjs': CONFIG,
      'a.js': 'var a = 1;\nexport { a };\n',
      'b.js': 'export const b = 1;\n',
    });

    const first = await lint(worker, ['./a.js', './b.js']);
    const pid = workerPid(worker.directory);
    writeFileSync(path.join(worker.root, 'a.js'), 'let a = 1;\nexport { a };\n');
    const second = await lint(worker, ['./a.js']);
    rmSync(worker.directory, { recursive: true });

    expect([first.status, ruleIdsOf(first.stdout)]).toEqual([1, [['no-var'], []]]);
    expect([second.status, ruleIdsOf(second.stdout)]).toEqual([0, [[]]]);
    expect(workerPid(path.join(worker.root, 'missing'))).toBeUndefined();
    expect(pid).toBeTypeOf('number');
    await vi.waitFor(
      () => {
        expect(isAlive(pid ?? 0)).toBe(false);
      },
      { timeout: 5000 },
    );
  });
  it('reports a crash the way the ESLint command line does', async () => {
    const worker = project({
      'eslint.config.mjs':
        "export default [{ files: ['**/*.js'], rules: { 'no-such-rule': 'error' } }];\n",
      'a.js': 'export const a = 1;\n',
    });

    const run = await lint(worker, ['./a.js']);
    rmSync(worker.directory, { recursive: true });

    expect([run.status, run.stdout]).toEqual([2, '']);
    expect(run.stderr).toMatch(/^Oops! Something went wrong! :\(\n\n[^\n]*no-such-rule[\s\S]*$/u);
  });
});

describe('answerOf', () => {
  it('reads and removes a reply that is there', async () => {
    const root = scratchTree({});
    const reply = replyPath(root, 'one');
    writeAtomically(reply, { status: 1, stdout: '[]', stderr: '' });

    expect(await answerOf(reply, process.pid, root)).toEqual({
      status: 1,
      stdout: '[]',
      stderr: '',
    });
    expect(existsSync(reply)).toBe(false);
  });
  it('waits while the worker lives and has not replied', async () => {
    const root = scratchTree({});

    expect(await answerOf(replyPath(root, 'one'), process.pid, root)).toBeUndefined();
  });
  it('reports a worker that never started or stopped, with the end of its log', async () => {
    const quiet = scratchTree({});
    const logged = scratchTree({ 'worker.log': 'start\nTypeError: broken\n' });

    expect([
      await answerOf(replyPath(quiet, 'one'), undefined, quiet),
      await answerOf(replyPath(logged, 'one'), undefined, logged),
    ]).toEqual([
      { status: 2, stdout: '', stderr: 'The ESLint worker stopped.\n' },
      { status: 2, stdout: '', stderr: 'The ESLint worker stopped.\nstart\nTypeError: broken\n' },
    ]);
  });
});

describe('commandLinePass', () => {
  it('takes the files after the separator, or right after the config without one', () => {
    expect([
      commandLinePass(['dir', 'config.mjs', '--', './a.ts'], '/root', 7),
      commandLinePass(['dir', 'config.mjs', './a.ts', './b.ts'], '/root', 7).files,
      commandLinePass([], '/root', 7).files,
    ]).toEqual([
      {
        directory: 'dir',
        configPath: 'config.mjs',
        files: ['./a.ts'],
        cwd: '/root',
        owner: 7,
        environment: undefined,
      },
      ['./a.ts', './b.ts'],
      [''],
    ]);
  });
});
