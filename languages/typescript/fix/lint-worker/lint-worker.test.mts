import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, describe, expect, it } from 'vitest';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { isAlive, pause, workerPid } from './worker-files.mts';

const client = fileURLToPath(checkoutModuleUrl(new URL('./worker-client.mjs', import.meta.url)));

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
  const workerDirectory = path.join(root, 'worker');
  mkdirSync(workerDirectory);
  return { root, workerDirectory };
}

function lint(root: string, workerDirectory: string, files: readonly string[]) {
  const run = spawnSync(
    process.execPath,
    [client, workerDirectory, path.join(root, 'eslint.config.mjs'), ...files],
    { cwd: root, encoding: 'utf8', env: { ...process.env, NITPICKER_ENGINE: 'off' } },
  );
  return { status: run.status, stdout: run.stdout, stderr: run.stderr };
}

function messagesOf(stdout: string): readonly (readonly string[])[] {
  const results: { readonly messages: readonly { readonly ruleId: string }[] }[] =
    JSON.parse(stdout);
  return results.map(({ messages }) => messages.map(({ ruleId }) => ruleId));
}

const CONFIG = "export default [{ files: ['**/*.js'], rules: { 'no-var': 'error' } }];\n";

describe('the ESLint fix worker', () => {
  it('answers each pass from one long-lived process and stops when its directory goes', async () => {
    const { root, workerDirectory } = project({
      'eslint.config.mjs': CONFIG,
      'a.js': 'var a = 1;\nexport { a };\n',
      'b.js': 'export const b = 1;\n',
    });

    const first = lint(root, workerDirectory, ['./a.js', './b.js']);
    const pid = workerPid(workerDirectory);
    writeFileSync(path.join(root, 'a.js'), 'let a = 1;\nexport { a };\n');
    const second = lint(root, workerDirectory, ['./a.js']);

    expect(first.status).toBe(1);
    expect(messagesOf(first.stdout)).toEqual([['no-var'], []]);
    expect(second.status).toBe(0);
    expect(messagesOf(second.stdout)).toEqual([[]]);
    expect(workerPid(workerDirectory)).toBe(pid);
    rmSync(workerDirectory, { recursive: true });
    for (let waited = 0; pid !== undefined && isAlive(pid) && waited < 100; waited += 1) {
      await pause(50);
    }
    expect(pid !== undefined && isAlive(pid)).toBe(false);
  });
  it('reports a crash the way the ESLint command line does', () => {
    const { root, workerDirectory } = project({
      'eslint.config.mjs':
        "export default [{ files: ['**/*.js'], rules: { 'no-such-rule': 'error' } }];\n",
      'a.js': 'export const a = 1;\n',
    });

    const run = lint(root, workerDirectory, ['./a.js']);

    expect(run.status).toBe(2);
    expect(run.stdout).toBe('');
    expect(run.stderr).toContain('Oops! Something went wrong!');
    expect(existsSync(workerDirectory)).toBe(true);
  });
});
