import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { recordEngine, recordingCalls } from './engine-recording.mts';
import { temporaryRepositories } from '../../test-support/temporary-repositories.mts';

const repositoryRoot = path.join(import.meta.dirname, '../../..');
const repository = temporaryRepositories('nitpicker-engine-recording-');

const ENGINE = `#!${process.execPath}
const { appendFileSync } = require('node:fs');
const call = process.argv.slice(2);
appendFileSync('calls.txt', call[0] + ' ' + process.env.LLVM_PROFILE_FILE + '\\n');
`;

function tracked(files: Readonly<Record<string, string>>): string {
  const root = repository(files);
  execFileSync('git', ['init', '--quiet'], { cwd: root });
  execFileSync('git', ['add', '--all'], { cwd: root });
  return root;
}

const sources = {
  'engine/tests/fixtures/a/A.java': 'class A {}\n',
  'engine/tests/fixtures/web/in-a-fixture.ts': 'export {};\n',
  'engine/src/main.rs': 'fn main() {}\n',
  'core/cli.mts': 'export {};\n',
};

function engineIn(root: string, body = ENGINE): string {
  const file = path.join(repository({ 'engine.cjs': body }), 'engine.cjs');
  execFileSync('chmod', ['+x', file], { cwd: root });
  return file;
}

function listed(call: readonly string[]): string[] {
  const list = call[call.indexOf('--files') + 1] ?? '';
  return readFileSync(list, 'utf8').trim().split('\n');
}

describe('recordingCalls', () => {
  it('gives each command files of its language, fixtures only for Java', () => {
    const root = tracked(sources);
    const calls = recordingCalls(root, root);

    const files = new Map(calls.map((call) => [call.join(' ').replaceAll(root, ''), listed(call)]));
    expect(files.get('java --files /java-from-root.txt --rules _SpotBugs')).toEqual([
      'engine/tests/fixtures/a/A.java',
    ]);
    expect(files.get('typescript-lint --files /typescript-from-root.txt')).toEqual([
      'core/cli.mts',
    ]);
    expect(
      files.get('context --language rust --project engine/src --files /rust-from-folder.txt'),
    ).toEqual(['main.rs']);
  });

  it('fails when a language has no file to record on', () => {
    const { 'engine/src/main.rs': _, ...withoutRust } = sources;
    const root = tracked(withoutRust);

    expect(() => recordingCalls(root, root)).toThrow('no rust files');
  });

  it('names rules that this repository has', () => {
    const call = recordingCalls(repositoryRoot, repository({})).find((words) =>
      words.includes('--xpath-rules'),
    );

    expect(existsSync(path.join(repositoryRoot, call?.at(-1) ?? 'missing'))).toBe(true);
  });
});

describe('recordEngine', () => {
  it('runs every call with one place for the recordings', () => {
    const root = tracked(sources);
    const recordings = path.join(root, 'recordings');

    const count = recordEngine(engineIn(root), root, recordings);

    const calls = readFileSync(path.join(root, 'calls.txt'), 'utf8').trim().split('\n');
    expect(calls).toHaveLength(count);
    expect(calls).toContain(`rust ${path.join(recordings, '%m.profraw')}`);
  });

  it('stops at a call that fails', () => {
    const root = tracked(sources);
    const engine = engineIn(root, `#!${process.execPath}\nprocess.exitCode = 3;\n`);

    expect(() => recordEngine(engine, root, path.join(root, 'recordings'))).toThrow(
      'exited with 3',
    );
  });

  it('stops when the engine cannot start', () => {
    const root = tracked(sources);

    expect(() => recordEngine(path.join(root, 'missing'), root, root)).toThrow('ENOENT');
  });
});
