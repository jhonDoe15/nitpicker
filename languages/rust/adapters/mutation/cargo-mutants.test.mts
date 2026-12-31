import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { availableParallelism } from 'node:os';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { commit, useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../../core/diff/git/test-support/fixture-files.mts';
import { readWorkspace } from '../execution/cargo-metadata.mts';
import { runMutants } from './cargo-mutants.mts';
import type { ProcessResult, RustContext, Spawn } from '../rust-types.mts';

vi.mock('node:os', async (importOriginal) => ({
  ...(await importOriginal()),
  availableParallelism: vi.fn(() => 4),
}));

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
const ONE_MUTANT = 'src/lib.rs:1:1: mutant\n';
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
    if (args.includes('--list')) {
      return reply(0, { stdout: ONE_MUTANT });
    }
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
    const spawn: Spawn = (_program, args, options) => {
      if (args.includes('--list')) {
        return reply(0, { stdout: ONE_MUTANT });
      }
      const [subcommand] = args;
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
    const context = { ...given, spawn: () => reply(0, { stdout: ONE_MUTANT }) };
    const packageOf = (own: string) => ({
      workspaceRoot: WORK,
      packages: [{ name: own, manifestPath: '', edition: '2021', targets: [] }],
    });
    runMutants(context, packageOf('shop'));
    writeFiles(build, { 'debug/shop': '', 'tmp/report': '' });

    runMutants(context, packageOf(name));

    expect(existsSync(build) ? readdirSync(build) : []).toEqual(kept);
  });

  it.each([
    [99, undefined],
    [100, '2'],
  ])('counts only the mutants in the diff and chooses jobs for %i mutants', (count, jobs) => {
    const { root, baseline } = changedProject({ 'sub/src/lib.rs': 'fn a() { 1; }\n' });
    const { context, target } = fake(reply(0), undefined, baseline);
    const calls: (readonly string[])[] = [];
    const spawn: Spawn = (_program, args, options) => {
      calls.push(args);
      if (args.includes('--list')) {
        return reply(0, { stdout: ONE_MUTANT.repeat(count) });
      }
      expect(options.env?.['CARGO_MUTANTS_JOBS']).toBe(jobs);
      const folder = jobs === undefined ? path.join(target, 'mutants-target') : 'target';
      expect(options.env?.['CARGO_TARGET_DIR']).toBe(folder);
      expect(options.env?.['CARGO_BUILD_BUILD_DIR']).toBe(folder);
      return reply(0);
    };

    runMutants({ ...context, projectRoot: root, spawn }, workspace(path.join(root, 'sub')));

    expect(calls).toHaveLength(2);
    expect(calls[0]).toEqual([...(calls[1] ?? []), '--list']);
    expect(calls[0]).toContain('--in-diff');
  });

  it.each([
    [2, [[]], '2'],
    [1, [[]], undefined],
    [2, [[{ kind: 'dev' }]], undefined],
    [2, [[], []], undefined],
    [4, [[{ kind: 'build' }]], '2'],
  ] as const)(
    'selects jobs on %i cores for package dependencies %j',
    (cores, dependencies, jobs) => {
      const { context } = fake(reply(0));
      const packages = dependencies.map((items, index) => ({
        name: String(index),
        manifest_path: path.join(WORK, 'Cargo.toml'),
        dependencies: items,
      }));
      const stdout = JSON.stringify({ workspace_root: WORK, packages });
      const spawn = vi.fn<Spawn>((_program, args) => {
        if (args[0] === 'metadata') {
          return reply(0, { stdout });
        }
        return reply(0, { stdout: ONE_MUTANT.repeat(100) });
      });
      const run = { ...context, spawn };
      const project = readWorkspace(run);

      vi.mocked(availableParallelism).mockReturnValueOnce(cores);
      runMutants(run, project);

      expect(spawn).toHaveBeenCalledTimes(jobs === undefined ? 2 : 3);
      expect(spawn.mock.lastCall?.[2].env?.['CARGO_MUTANTS_JOBS']).toBe(jobs);
    },
  );

  it('leaves the kept build alone when the filtered list is empty', () => {
    const { context, target } = fake(reply(0));
    const build = path.join(target, 'mutants-target');
    writeFiles(build, { 'tmp/marker': '' });
    const spawn: Spawn = vi.fn(() => reply(0, { stdout: '\n' }));

    expect(runMutants({ ...context, spawn }, workspace(WORK))).toEqual(SKIPPED_RUN);

    expect(spawn).toHaveBeenCalledExactlyOnceWith(
      'cargo',
      expect.arrayContaining(['--list']),
      expect.anything(),
    );
    expect(existsSync(path.join(build, 'tmp/marker'))).toBe(true);
  });

  it.each([
    [1, {}],
    [2, {}],
    [3, {}],
    [4, { CARGO_BUILD_BUILD_DIR: '/shared' }],
    [4, { CARGO_BUILD_TARGET_DIR: '/target' }],
  ] as const)(
    'avoids listing when parallel copies are unsuitable on %i cores with %j',
    (cores, environment) => {
      vi.mocked(availableParallelism).mockReturnValueOnce(cores);
      const { context, target } = fake(reply(0));
      const build = path.join(target, 'mutants-target');
      const spawn: Spawn = vi.fn(() => reply(0));

      runMutants({ ...context, environment, spawn }, workspace(WORK));

      expect(spawn).toHaveBeenCalledExactlyOnceWith(
        'cargo',
        expect.not.arrayContaining(['--list']),
        expect.anything(),
      );
      const env = vi.mocked(spawn).mock.calls[0]?.[2].env;
      expect([env?.['CARGO_TARGET_DIR'], env?.['CARGO_BUILD_BUILD_DIR']]).toEqual([build, build]);
    },
  );

  it('still runs with a kept build if listing fails', () => {
    const { context, target } = fake(reply(0));
    const spawn = vi
      .fn<Spawn>()
      .mockReturnValueOnce(reply(1, { stdout: ONE_MUTANT.repeat(100) }))
      .mockReturnValueOnce(reply(0));

    expect(runMutants({ ...context, spawn }, workspace(WORK))).toEqual(SKIPPED_RUN);

    expect(spawn).toHaveBeenCalledTimes(2);
    expect(spawn.mock.calls[0]?.[1]).toEqual([
      'mutants',
      '--output',
      expect.any(String),
      '--no-shuffle',
      '--cap-lints=true',
      '--workspace',
      '--list',
    ]);
    expect(spawn.mock.calls[1]?.[2].env?.['CARGO_TARGET_DIR']).toBe(
      path.join(target, 'mutants-target'),
    );
  });

  it.each(['1', '2', '4'])('honours an explicit job count of %s without listing', (jobs) => {
    const { context } = fake(reply(0));
    const folders: unknown[] = [];
    const spawn: Spawn = (_program, _args, options) => {
      expect(options.env?.['CARGO_MUTANTS_JOBS']).toBe(jobs);
      folders.push(options.env?.['CARGO_TARGET_DIR']);
      return reply(0);
    };

    const environment = { CARGO_MUTANTS_JOBS: jobs, CARGO_BUILD_BUILD_DIR: '/configured' };
    runMutants({ ...context, spawn, environment }, workspace(WORK));

    expect(folders).toEqual([undefined]);
  });
});
