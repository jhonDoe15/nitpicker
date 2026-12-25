import { execFileSync } from 'node:child_process';
import { chmodSync, readdirSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { recordEngine, recordingCalls } from './engine-recording.mts';
import { engineEnvironment } from '../../../shared/engine/engine-environment.config.mts';
import { findEngine } from '../../../shared/engine/engine-binary.mts';
import { temporaryRepositories } from '../../test-support/temporary-repositories.mts';

const realEngine = findEngine(engineEnvironment());
const repository = temporaryRepositories('nitpicker-engine-recording-');

const EXECUTABLE = 0o755;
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

function engineWith(body = ENGINE): string {
  const file = path.join(repository({ 'engine.cjs': body }), 'engine.cjs');
  chmodSync(file, EXECUTABLE);
  return file;
}

function listed(call: readonly string[]): string[] {
  const list = call[call.indexOf('--files') + 1] ?? '';
  if (!call.includes('--files')) {
    return [];
  }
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

  it('covers the commands that most of a run is spent in', () => {
    const root = tracked(sources);
    const calls = recordingCalls(root, root);

    expect([...new Set(calls.map(([command]) => command))].toSorted()).toEqual([
      'call-sites',
      'context',
      'java',
      'java-reuse',
      'rust',
      'rust-reuse',
      'rust-structure',
      'typescript-lint',
      'typescript-reuse',
      'typescript-structure',
    ]);
    const families = calls.flatMap((call) =>
      call.includes('--rules') ? [call[call.indexOf('--rules') + 1]] : [],
    );
    expect(families).toEqual(['_ErrorProne', '_XPath', '_SpotBugs', '_JavacLint', 'Checkstyle']);
  });

  it('fails when a language has no file to record on', () => {
    const { 'engine/src/main.rs': _, ...withoutRust } = sources;
    const root = tracked(withoutRust);

    expect(() => recordingCalls(root, root)).toThrow('no rust files');
  });
});

describe('recordEngine', () => {
  it('runs every call with one place for the recordings', () => {
    const root = tracked(sources);
    const recordings = path.join(root, 'recordings');

    const count = recordEngine(engineWith(), root, recordings);

    const calls = readFileSync(path.join(root, 'calls.txt'), 'utf8').trim().split('\n');
    expect(calls).toHaveLength(count);
    expect(calls).toContain(`rust ${path.join(recordings, '%m.profraw')}`);
  });

  it.skipIf(realEngine === undefined)('makes only calls that the engine answers', () => {
    const root = tracked({ ...sources, 'engine/tests/rules/all.json': '[]\n' });
    const recordings = path.join(root, 'recordings');

    const count = recordEngine(realEngine ?? '', root, recordings);

    const answers = path.join(recordings, 'answers');
    const written = readdirSync(answers).filter((name) => !name.endsWith('.txt'));
    expect(written).toHaveLength(count);
    expect(written.filter((name) => statSync(path.join(answers, name)).size === 0)).toEqual([]);
  });

  it('stops at a call that fails', () => {
    const root = tracked(sources);
    const engine = engineWith(`#!${process.execPath}\nprocess.exitCode = 3;\n`);

    expect(() => recordEngine(engine, root, path.join(root, 'recordings'))).toThrow(
      'exited with 3',
    );
  });

  it('stops when the engine cannot start', () => {
    const root = tracked(sources);

    expect(() => recordEngine(path.join(root, 'missing'), root, root)).toThrow('ENOENT');
  });
});

describe('cli', () => {
  const cli = path.join(import.meta.dirname, 'cli.mts');

  it('records the checkout it runs in', () => {
    const root = tracked(sources);

    const printed = execFileSync(process.execPath, [cli, engineWith(), 'recordings'], {
      cwd: root,
      encoding: 'utf8',
    });

    expect(printed).toMatch(/^Recorded \d+ calls of the engine\n$/u);
    expect(readdirSync(path.join(root, 'recordings'))).toEqual(['answers']);
  });

  it('asks for the engine and the folder', () => {
    expect(() => execFileSync(process.execPath, [cli], { stdio: 'pipe' })).toThrow(
      'usage: cli.mts',
    );
  });
});
