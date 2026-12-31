import { spawnSync } from 'node:child_process';
import { mkdirSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { writeFiles } from '../test-support/fixture-files.mts';
import { commit, fixtureGit, useGitFixtures } from '../test-support/git-repository.mts';
import { tracedGit } from '../../../projects/run/test-support/git-trace.mts';
import {
  captureWorkingTree,
  resolveComparison,
  treeOfCommit,
  UNDECLARED_PROJECTS_FILE,
} from './git.mts';
import { commitOf, resolveBase } from './base-ref.mts';
import { GitCommandError, runGit } from './command.mts';

const { createGitRepository, temporaryRoot } = useGitFixtures();

const SECOND = Date.UTC(2026, 0, 1) / 1000;

describe('a repository folder git cannot start in', () => {
  it('fails instead of reading as a missing commit', () => {
    const folder = path.join(createGitRepository().root, 'missing');

    expect(() => commitOf(folder, 'HEAD')).toThrow('ENOENT');
  });
});

describe('the tree of a commit', () => {
  it('is asked once per commit and differs between commits', () => {
    const { root, baseSha } = createGitRepository();
    writeFiles(root, { 'added.txt': 'added\n' });
    commit(root, 'more');
    const headSha = commitOf(root, 'HEAD') ?? '';
    const questions = tracedGit(temporaryRoot, /built-in: git rev-parse/u);

    const trees = [baseSha, headSha, baseSha].map((sha) => treeOfCommit(root, sha));

    expect(questions()).toHaveLength(2);
    expect([trees[0] === trees[2], trees[0] === trees[1]]).toEqual([true, false]);
  });
});

describe('runGit', () => {
  it('lets git write a checkout with several workers', () => {
    const { root } = createGitRepository();

    expect(runGit(root, ['config', 'checkout.workers'])).toBe('4\n');
  });
});

describe('captureWorkingTree', () => {
  it.each([
    ['at the start of', 0],
    ['at the very end of', 0.9996],
  ])(
    'captures a same-size edit when the index was written %s that second',
    (_moment, indexOffset) => {
      const repository = createGitRepository();
      fixtureGit(repository.root, ['config', 'core.checkStat', 'minimal']);
      const filePath = path.join(repository.root, 'a.txt');
      writeFileSync(filePath, 'old\n');
      utimesSync(filePath, SECOND, SECOND);
      commit(repository.root, 'add a');
      const headSha = fixtureGit(repository.root, ['rev-parse', 'HEAD']).trim();
      const indexTime = SECOND + indexOffset;
      utimesSync(path.join(repository.root, '.git', 'index'), indexTime, indexTime);
      writeFileSync(filePath, 'new\n');
      utimesSync(filePath, SECOND, SECOND);

      const capturedSha = captureWorkingTree(repository.root, headSha);

      expect(fixtureGit(repository.root, ['show', `${capturedSha}:a.txt`])).toBe('new\n');
    },
  );

  it('leaves the list of undeclared projects that the run wrote out of the tree', () => {
    const { root } = createGitRepository({ 'a.txt': 'old\n' });
    const headSha = fixtureGit(root, ['rev-parse', 'HEAD']).trim();
    const folder = path.join(root, 'reports', 'quality', 'diff');
    mkdirSync(folder, { recursive: true });
    writeFileSync(path.join(folder, UNDECLARED_PROJECTS_FILE), 'svc/a (Gradle build)\n');

    expect(captureWorkingTree(root, headSha)).toBe(headSha);
    writeFileSync(path.join(root, UNDECLARED_PROJECTS_FILE), 'own\n');
    expect(
      fixtureGit(root, ['diff', '--name-only', headSha, captureWorkingTree(root, headSha)]),
    ).toBe(`${UNDECLARED_PROJECTS_FILE}\n`);
  });

  it('leaves the reports of earlier runs out of the tree, unless git tracks them', () => {
    const tracked = 'svc/reports/quality/snapshot/kept.txt';
    const deleted = 'svc/reports/quality/snapshot/gone.txt';
    const { root } = createGitRepository({ [tracked]: 'old\n', [deleted]: 'old\n' });
    const headSha = fixtureGit(root, ['rev-parse', 'HEAD']).trim();
    for (const folder of ['reports/quality/snapshot', 'svc/reports/quality/diff']) {
      mkdirSync(path.join(root, folder, 'logs'), { recursive: true });
      writeFileSync(path.join(root, folder, 'report.sarif'), '{}\n');
      writeFileSync(path.join(root, folder, 'logs', 'run.log'), 'done\n');
    }

    expect(captureWorkingTree(root, headSha)).toBe(headSha);
    writeFileSync(path.join(root, tracked), 'new\n');
    rmSync(path.join(root, deleted));
    const source = 'src/reports/quality/diff/view.ts';
    mkdirSync(path.join(root, path.dirname(source)), { recursive: true });
    writeFileSync(path.join(root, source), 'export {};\n');
    expect(
      fixtureGit(root, ['diff', '--name-only', headSha, captureWorkingTree(root, headSha)]),
    ).toBe(`${source}\n${deleted}\n${tracked}\n`);
  });

  it('captures a sparse checkout with tracked reports outside its cone', () => {
    const { root } = createGitRepository({
      'keep/a.txt': 'old\n',
      'svc/reports/quality/diff/report.sarif': '{}\n',
    });
    fixtureGit(root, ['sparse-checkout', 'set', 'keep']);
    writeFileSync(path.join(root, 'keep', 'a.txt'), 'new\n');
    const headSha = fixtureGit(root, ['rev-parse', 'HEAD']).trim();

    const capturedSha = captureWorkingTree(root, headSha);

    expect(fixtureGit(root, ['diff', '--name-only', headSha, capturedSha])).toBe('keep/a.txt\n');
  });

  it('leaves out the copies that a fixer writes beside a file before it replaces it', () => {
    const { root, baseSha } = createGitRepository({ 'src/a.txt': 'old\n' });
    writeFiles(root, { 'src/.a.txt.0f3c.nitpicker-fix': 'new\n', 'src/b.txt': 'added\n' });

    const capturedSha = captureWorkingTree(root, baseSha);

    expect(fixtureGit(root, ['diff', '--name-only', baseSha, capturedSha])).toBe('src/b.txt\n');
  });

  it('produces the same commit SHA for an unchanged dirty working tree', () => {
    const repository = createGitRepository({ 'a.txt': 'old\n' });
    const headSha = fixtureGit(repository.root, ['rev-parse', 'HEAD']).trim();
    writeFileSync(path.join(repository.root, 'a.txt'), 'dirty\n');

    const first = captureWorkingTree(repository.root, headSha);
    const second = captureWorkingTree(repository.root, headSha);

    expect(first).not.toBe(headSha);
    expect(second).toBe(first);
  });
});

describe('resolveComparison', () => {
  it.each([
    [
      [],
      'develop',
      'The repository has no remote to fetch it from: pass a local branch, tag or commit that HEAD shares history with.',
    ],
    [
      ['gitlab'],
      'develop',
      'No remote is named "origin" (remotes: gitlab). Fetch the branch from one and retry.',
    ],
    [
      ['gitlab', 'github'],
      'origin/develop',
      'No remote is named "origin" (remotes: github, gitlab). Fetch the branch from one and retry.',
    ],
    [
      ['gitlab'],
      'release/1.x',
      'No remote is named "release" or "origin" (remotes: gitlab). Fetch the branch from one and retry.',
    ],
    [['gitlab'], 'gitlab/develop', "Run `git fetch 'gitlab' 'develop'` and retry."],
    [['origin'], 'release/1.x', "Run `git fetch 'origin' 'release/1.x'` and retry."],
  ])('with remotes %j, says how to get a missing %s', (remotes, baseRef, advice) => {
    const repository = createGitRepository();
    for (const remote of remotes) {
      fixtureGit(repository.root, ['remote', 'add', remote, path.join(repository.root, remote)]);
    }

    expect(() => resolveComparison(repository.root, baseRef)).toThrow(
      new Error(`Cannot resolve base ref "${baseRef}". ${advice}`),
    );
  });
});

describe('GitCommandError', () => {
  it('has no exit code for a git command that a signal ended', () => {
    const result = spawnSync('sh', ['-c', 'kill -9 $$'], { encoding: 'utf8', timeout: 10_000 });
    const error = new GitCommandError({ args: ['status'], cwd: '/repository', result });

    expect([error.exitCode, error.message]).toEqual([
      undefined,
      'git status failed in /repository: no diagnostic output',
    ]);
  });
});

describe('the base of a branch that tracks a local branch', () => {
  it('uses the tracked branch, unless that branch is gone', () => {
    const { root } = createGitRepository();
    fixtureGit(root, ['branch', '-q', '-m', 'trunk']);
    fixtureGit(root, ['checkout', '-q', '-b', 'topic', '--track', 'trunk']);
    fixtureGit(root, ['commit', '-q', '--allow-empty', '-m', 'next']);
    const inferred = () => resolveBase({ repositoryRoot: root, environment: {}, staged: false });

    expect(inferred()).toEqual({ baseRef: 'trunk', source: 'upstream' });
    fixtureGit(root, ['branch', '-q', '-D', 'trunk']);
    expect(inferred).toThrow(/^No base found/u);
  });
});
