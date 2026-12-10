import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { scratchTrees } from '../../../../shared/test-support/scratch-trees.mts';
import { fieldOf, listOf, parseJson } from '../../../../shared/values/readers.mts';
import { lintThroughWorker } from './worker-client.mts';
import { exists, isAlive, workerPid } from './worker-files.mts';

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
  it('tells a missing file from a path it cannot check', async () => {
    const root = scratchTree({ 'file.txt': '' });
    const file = path.join(root, 'file.txt');
    const inside = path.join(file, 'inside');

    expect([await exists(file), await exists(path.join(root, 'missing'))]).toEqual([true, false]);
    const failure = await exists(inside).then(
      () => undefined,
      (error: unknown) => [fieldOf(error, 'code'), fieldOf(error, 'path')],
    );
    expect(failure).toEqual(['ENOTDIR', inside]);
  });
});
