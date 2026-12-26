import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { commit, useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../../core/diff/git/test-support/fixture-files.mts';
import { runMutants } from './cargo-mutants.mts';
import type { ProcessResult, RustContext, Spawn } from '../rust-types.mts';

const { createGitRepository, temporaryRoot } = useGitFixtures();

const BASE_FILES = { 'sub/src/lib.rs': 'fn a() {}\n', 'sub/README.md': 'one\n' };
const MUTANT_ENTRY = {
  scenario: {
    Mutant: {
      file: 'src/lib.rs',
      span: { start: { line: 1, column: 1 }, end: { line: 1, column: 9 } },
      replacement: '()',
      genre: 'FnValue',
    },
  },
  summary: 'MissedMutant',
};
const OUTCOMES = JSON.stringify({
  outcomes: [{ scenario: 'Baseline', summary: 'Success' }, MUTANT_ENTRY],
});
const OUTCOMES_RUN = {
  baseline: 'passed',
  mutants: [
    {
      file: 'src/lib.rs',
      line: 1,
      column: 1,
      endLine: 1,
      endColumn: 9,
      genre: 'FnValue',
      replacement: '()',
      summary: 'MissedMutant',
    },
  ],
};
const WORK = '/work';
const FAILED = 'cargo-mutants-failed';
const SKIPPED_RUN = { baseline: 'skipped', mutants: [] };

function reply(status: number | null, extra: Partial<ProcessResult> = {}): ProcessResult {
  return { status, stdout: '', stderr: '', ...extra };
}

type Fake = {
  readonly context: RustContext;
  readonly calls: (readonly string[])[];
  readonly target: string;
};

function fake(result: ProcessResult, outcomes?: string, baselineRoot?: string): Fake {
  const target = temporaryRoot('nitpicker-mutants-target-');
  const calls: (readonly string[])[] = [];
  const spawn: Spawn = (_program, args) => {
    calls.push(args);
    if (outcomes !== undefined) {
      mkdirSync(path.join(target, 'mutants.out'));
      writeFileSync(path.join(target, 'mutants.out', 'outcomes.json'), outcomes);
    }
    return result;
  };
  const context: RustContext = {
    projectRoot: WORK,
    liveRoot: WORK,
    environment: {},
    spawn,
    timeoutMs: 60000,
    targetDirectory: target,
    snapshot: 'head',
    baselineRoot,
  };
  return { context, calls, target };
}

function workspace(workspaceRoot: string) {
  return { workspaceRoot, packages: [] };
}

function changedProject(change: Record<string, string>): { root: string; baseline: string } {
  const baseline = createGitRepository(BASE_FILES).root;
  const { root } = createGitRepository(BASE_FILES);
  writeFiles(root, change);
  commit(root, 'change');
  return { root, baseline };
}

describe('runMutants', () => {
  it('mutates the whole workspace and reads the outcomes when there is no base to compare', () => {
    const { context, calls } = fake(reply(2), OUTCOMES);

    expect(runMutants(context, workspace(WORK))).toEqual(OUTCOMES_RUN);
    expect(calls).toEqual([
      [
        'mutants',
        '--output',
        context.targetDirectory,
        '--no-shuffle',
        '--cap-lints=true',
        '--workspace',
      ],
    ]);
  });

  it('mutates only the Rust lines the change touched, in a workspace below the project root', () => {
    const { root, baseline } = changedProject({ 'sub/src/lib.rs': 'fn a() { 1; }\n' });
    const { context, calls, target } = fake(reply(3), OUTCOMES, baseline);

    const run = runMutants({ ...context, projectRoot: root }, workspace(path.join(root, 'sub')));

    const diffFile = path.join(target, 'mutants.diff');
    expect(run).toEqual(OUTCOMES_RUN);
    expect(calls).toEqual([
      ['mutants', '--output', target, '--no-shuffle', '--cap-lints=true', '--in-diff', diffFile],
    ]);
    expect(readFileSync(diffFile, 'utf8').split('\n').slice(0, 3)).toEqual([
      'diff --git a/src/lib.rs b/src/lib.rs',
      expect.stringMatching(/^index /u),
      '--- a/src/lib.rs',
    ]);
  });

  it('skips mutation when the change touched no Rust file', () => {
    const { root, baseline } = changedProject({ 'sub/README.md': 'two\n' });
    const { context, calls, target } = fake(reply(0), undefined, baseline);

    const run = runMutants({ ...context, projectRoot: root }, workspace(path.join(root, 'sub')));

    expect(run).toEqual(SKIPPED_RUN);
    expect(calls).toEqual([]);
    expect(existsSync(path.join(target, 'mutants.diff'))).toBe(false);
  });

  it('skips mutation when cargo-mutants found nothing to mutate', () => {
    const { context } = fake(reply(0));

    expect(runMutants(context, workspace(WORK))).toEqual(SKIPPED_RUN);
  });

  it('fails the step when cargo-mutants fails, does not start, or leaves no outcomes', () => {
    const failed = (context: RustContext) => {
      try {
        runMutants(context, workspace(WORK));
        return undefined;
      } catch (error: unknown) {
        return error instanceof Error ? [error.message, Reflect.get(error, 'rule')] : undefined;
      }
    };

    expect([
      failed(fake(reply(1, { stderr: 'boom' })).context),
      failed(fake(reply(null, { error: { code: 'ETIMEDOUT' } })).context),
      failed(fake(reply(2)).context),
      failed(fake(reply(null)).context),
    ]).toEqual([
      ['cargo mutants exited 1:\nboom', FAILED],
      ['cargo mutants timed out after 1 minutes', FAILED],
      ['cargo mutants exited 2:\nno diagnostic output', FAILED],
      ['cargo mutants exited null:\nno diagnostic output', FAILED],
    ]);
  });

  it.each([
    [0, true],
    [1, false],
  ])('cleans the workspace members out of the kept build, status %i', (status, kept) => {
    const { context: given, target } = fake(reply(0));
    const build = path.join(target, 'mutants-target');
    const calls: unknown[] = [];
    const spawn: Spawn = (_program, [subcommand], options) => {
      const folders = [options.env?.['CARGO_TARGET_DIR'], options.env?.['CARGO_BUILD_BUILD_DIR']];
      calls.push([subcommand, ...folders, existsSync(build)]);
      writeFiles(build, { 'debug/deps/libserde.rlib': '' });
      return reply(subcommand === 'clean' ? status : 0);
    };
    const context = { ...given, spawn };
    const shop = { name: 'shop', manifestPath: '', edition: '2021', targets: [] };
    const project = { workspaceRoot: WORK, packages: [shop] };

    runMutants(context, project);
    runMutants(context, project);

    expect(calls).toEqual([
      ['mutants', build, build, false],
      ['clean', build, build, true],
      ['mutants', build, build, kept],
    ]);
  });

  it.each([
    ['shop', ['debug']],
    ['cart', []],
  ])('keeps no test file, and no build of a package gone, with %s left', (name, kept) => {
    const { context: given, target } = fake(reply(0));
    const build = path.join(target, 'mutants-target');
    const context = { ...given, spawn: () => reply(0) };
    const packageOf = (own: string) => ({
      workspaceRoot: WORK,
      packages: [{ name: own, manifestPath: '', edition: '2021', targets: [] }],
    });
    runMutants(context, packageOf('shop'));
    writeFiles(build, { 'debug/shop': '', 'tmp/report': '' });

    runMutants(context, packageOf(name));

    expect(existsSync(build) ? readdirSync(build) : []).toEqual(kept);
  });

  it('leaves the build folder to copies that build at the same time', () => {
    const { context } = fake(reply(0));
    const folders: unknown[] = [];
    const spawn: Spawn = (_program, _args, options) => {
      folders.push(options.env?.['CARGO_TARGET_DIR']);
      return reply(0);
    };

    const environment = { CARGO_MUTANTS_JOBS: '2' };
    runMutants({ ...context, spawn, environment }, workspace(WORK));

    expect(folders).toEqual([undefined]);
  });
});
