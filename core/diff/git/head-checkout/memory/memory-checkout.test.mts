import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { removeTrackedTemporaryPaths } from '../../../../tooling/temporary-files.mts';
import { runGit } from '../../repository/command.mts';
import { useGitFixtures } from '../../test-support/git-repository.mts';
import type { HeldCheckout } from '../reusable-checkout.mts';
import {
  addMemoryWorktree,
  holdMemoryCheckout,
  removeAbandonedCheckouts,
} from './memory-checkout.mts';

const { createGitRepository, temporaryRoot } = useGitFixtures();
const MODULE = JSON.stringify(new URL('memory-checkout.mts', import.meta.url).href);

function project() {
  const repository = createGitRepository({ 'src/a.ts': 'a\n' });
  return { ...repository, parent: temporaryRoot('nitpicker-memory-') };
}

type Project = ReturnType<typeof project>;

function checkedOut({ root, baseSha, parent }: Project): HeldCheckout | undefined {
  const held = holdMemoryCheckout(root, parent);
  addMemoryWorktree(root, held?.lease.worktreeRoot ?? '', baseSha);
  return held;
}

function killedRun({ root, baseSha, parent }: Project): NodeJS.Signals | null {
  const script = [
    `import { addMemoryWorktree, holdMemoryCheckout } from ${MODULE};`,
    'const [root, parent, sha] = process.argv.slice(1);',
    'const held = holdMemoryCheckout(root, parent);',
    'addMemoryWorktree(root, held.lease.worktreeRoot, sha);',
    "process.kill(process.pid, 'SIGKILL');",
  ].join('\n');
  const flags = ['--input-type=module', '--eval', script];
  return spawnSync(process.execPath, [...flags, root, parent, baseSha]).signal;
}

function worktrees(root: string): number {
  return runGit(root, ['worktree', 'list']).trim().split('\n').length;
}

describe('a head checkout in memory', () => {
  it('holds the commit and goes with its folder and its entry in git', () => {
    const repository = project();
    const held = checkedOut(repository);
    const worktree = held?.worktreeAt(held.lease.worktreeRoot);

    expect(readFileSync(path.join(worktree?.worktreeRoot ?? '', 'src/a.ts'), 'utf8')).toBe('a\n');
    expect(worktree?.remove()).toBeUndefined();
    expect([readdirSync(repository.parent), worktrees(repository.root)]).toEqual([[], 1]);
  });

  it('goes when the run is stopped, after what still fills it', () => {
    const repository = project();
    const held = checkedOut(repository);
    const seen: boolean[] = [];
    held?.whenStopped(() => {
      seen.push(existsSync(held.lease.worktreeRoot));
    });

    removeTrackedTemporaryPaths();

    expect([seen, readdirSync(repository.parent), worktrees(repository.root)]).toEqual([
      [true],
      [],
      1,
    ]);
  });

  it('is left by a killed run until the next one, which keeps that of a run still going', () => {
    const repository = project();
    const other = project();
    const running = checkedOut(repository);

    expect([killedRun(repository), killedRun({ ...other, parent: repository.parent })]).toEqual([
      'SIGKILL',
      'SIGKILL',
    ]);
    expect([readdirSync(repository.parent).length, worktrees(repository.root)]).toEqual([3, 3]);

    removeAbandonedCheckouts(repository.root, repository.parent);

    expect(readdirSync(repository.parent)).toEqual([
      path.basename(running?.lease.temporaryRoot ?? ''),
    ]);
    expect(worktrees(repository.root)).toBe(2);
    running?.release();
  });

  it('is not made where no folder can be', () => {
    const { root, parent } = project();

    expect(holdMemoryCheckout(root, path.join(parent, 'missing'))).toBeUndefined();
  });
});
