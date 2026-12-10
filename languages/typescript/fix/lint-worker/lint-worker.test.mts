import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { fieldOf, listOf, parseJson } from '../../../../shared/values/readers.mts';
import { lintThroughWorker } from './worker-client.mts';
import { isAlive, workerPid } from './worker-files.mts';

const roots: string[] = [];

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

function project(files: Readonly<Record<string, string>>) {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-lint-worker-'));
  roots.push(root);
  for (const [name, text] of Object.entries(files)) {
    writeFileSync(path.join(root, name), text);
  }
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
