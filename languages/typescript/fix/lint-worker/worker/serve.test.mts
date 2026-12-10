import { existsSync, mkdirSync, readdirSync, rmSync } from 'node:fs';
import path from 'node:path';
import { ESLint } from 'eslint';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { engineFindingsFile } from '../../../../../shared/engine/engine-findings-file.mts';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { fieldOf, listOf, parseJson } from '../../../../../shared/values/readers.mts';
import { readReply, replyPath, requestPath, writeAtomically } from '../worker-files.mts';
import { serve, type Worker, workerOf } from './serve.mts';

const scratchTree = scratchTrees('nitpicker-lint-serve-');

const CONFIG = "export default [{ files: ['**/*.js'], rules: { 'no-var': 'error' } }];\n";

afterEach(() => {
  vi.restoreAllMocks();
});

function project() {
  const root = scratchTree({
    'eslint.config.mjs': CONFIG,
    'a.js': 'var a = 1;\nexport { a };\n',
    'b.js': 'export const b = 1;\n',
  });
  const directory = path.join(root, 'worker');
  mkdirSync(directory);
  return { root, directory };
}

function unexpectedWarning(text: string): void {
  throw new Error(`unexpected warning: ${text}`);
}

function realEslint(root: string): ESLint {
  return new ESLint({ cwd: root, overrideConfigFile: path.join(root, 'eslint.config.mjs') });
}

async function answer(worker: Worker, id: string, files: readonly string[]) {
  writeAtomically(requestPath(worker.directory, id), { files });
  await vi.waitFor(() => {
    expect(existsSync(replyPath(worker.directory, id))).toBe(true);
  });
  return readReply(replyPath(worker.directory, id));
}

function ruleIdsOf(stdout: string): readonly (readonly unknown[])[] {
  return listOf(parseJson(stdout)).map((result) =>
    listOf(fieldOf(result, 'messages')).map((message) => fieldOf(message, 'ruleId')),
  );
}

describe('serve', () => {
  it('lints each request with the replay of its pass set, then stops when its folder goes', async () => {
    const { root, directory } = project();
    const replays: (string | undefined)[] = [];
    const eslint = realEslint(root);
    const worker: Worker = {
      directory,
      owner: process.pid,
      eslint: {
        calculateConfigForFile: (file) => eslint.calculateConfigForFile(file),
        lintFiles: (files) => {
          replays.push(engineFindingsFile());
          return eslint.lintFiles(files);
        },
      },
      replay: (files, pass) =>
        Promise.resolve(files.length > 1 ? path.join(pass, 'replay.jsonl') : undefined),
      warn: unexpectedWarning,
    };
    const served = serve(worker);

    const first = await answer(worker, 'first', ['a.js', 'b.js']);
    const second = await answer(worker, 'second', ['b.js']);
    rmSync(directory, { recursive: true });

    expect(await served).toBe(true);
    expect([
      first.status,
      ruleIdsOf(first.stdout),
      second.status,
      ruleIdsOf(second.stdout),
    ]).toEqual([1, [['no-var'], []], 0, [[]]]);
    expect(replays).toEqual([path.join(directory, 'pass-first', 'replay.jsonl'), undefined]);
    expect(engineFindingsFile()).toBeUndefined();
  });

  it('runs the pass in JavaScript when the replay fails, and reports a lint crash', async () => {
    const { root, directory } = project();
    const warnings: string[] = [];
    const bare = new Error('bare');
    Reflect.deleteProperty(bare, 'stack');
    const failures: (() => Promise<ESLint.LintResult[]>)[] = [
      () => Promise.reject(new Error('broken config')),
      () => Promise.reject(bare),
      () => {
        AbortSignal.abort('not an error').throwIfAborted();
        return Promise.resolve([]);
      },
    ];
    const eslint = realEslint(root);
    const worker: Worker = {
      directory,
      owner: process.pid,
      eslint: {
        calculateConfigForFile: (file) => eslint.calculateConfigForFile(file),
        lintFiles: (files) => {
          const fail = failures.shift();
          return fail === undefined ? eslint.lintFiles(files) : fail();
        },
      },
      replay: () => Promise.reject(new Error('engine crashed')),
      warn: (text) => {
        warnings.push(text);
      },
    };
    const served = serve(worker);

    const crashes = [
      await answer(worker, 'one', ['a.js']),
      await answer(worker, 'two', ['a.js']),
      await answer(worker, 'three', ['a.js']),
    ];
    const linted = await answer(worker, 'four', ['a.js']);
    rmSync(directory, { recursive: true });
    await served;

    expect(crashes.map(({ status, stdout }) => [status, stdout])).toEqual([
      [2, ''],
      [2, ''],
      [2, ''],
    ]);
    expect(crashes.map(({ stderr }) => stderr.split('\n').slice(0, 3))).toEqual([
      ['Oops! Something went wrong! :(', '', 'Error: broken config'],
      ['Oops! Something went wrong! :(', '', 'bare'],
      ['Oops! Something went wrong! :(', '', 'not an error'],
    ]);
    expect([linted.status, ruleIdsOf(linted.stdout)]).toEqual([1, [['no-var']]]);
    expect(warnings).toEqual(
      [...crashes, linted].map(
        () =>
          'The engine replay failed, so this pass runs every rule in JavaScript: Error: engine crashed\n',
      ),
    );
  });

  it('writes no reply when its folder goes while it lints', async () => {
    const { root, directory } = project();
    const worker: Worker = {
      directory,
      owner: process.pid,
      eslint: realEslint(root),
      replay: () => {
        rmSync(directory, { recursive: true });
        return Promise.resolve(undefined);
      },
      warn: unexpectedWarning,
    };
    writeAtomically(requestPath(directory, 'gone'), { files: ['a.js'] });

    expect(await serve(worker)).toBe(true);
    expect(readdirSync(root).sort()).toEqual(['a.js', 'b.js', 'eslint.config.mjs']);
  });
});

describe('workerOf', () => {
  it('reads the folder, the config and the owner from the command line', () => {
    const root = scratchTree({ 'eslint.config.mjs': CONFIG });
    const worker = workerOf(
      ['folder', 'eslint.config.mjs', '42'],
      root,
      { NITPICKER_ENGINE: 'off' },
      unexpectedWarning,
    );

    expect([worker.directory, worker.owner, worker.warn]).toEqual([
      'folder',
      42,
      unexpectedWarning,
    ]);
  });
  it('refuses an empty command line, which names no config', () => {
    const root = scratchTree({ 'eslint.config.mjs': CONFIG });

    expect(() => workerOf([], root, { NITPICKER_ENGINE: 'off' }, unexpectedWarning)).toThrow(
      "'overrideConfigFile' must be a non-empty string, null, or true.",
    );
  });
});
