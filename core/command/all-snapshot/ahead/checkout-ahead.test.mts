import { existsSync, readFileSync, rmSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../diff/git/test-support/git-repository.mts';
import { captureWorkingTree } from '../../../diff/git/repository/git.mts';
import { addReusableHeadWorktree } from '../../../diff/git/head-checkout/reusable-checkout.mts';
import { runStamp } from '../../../diff/reporting/run-stamp/run-stamp.mts';
import { temporaryRootMaker } from '../../../test-support/temporary-roots.mts';
import { captureSnapshot } from './captured-snapshot.mts';
import { runMemoryMegabytes } from '../../../../shared/processes/memory/available-memory.mts';
import { hostRefusal, sizeRefusal } from '../../../diff/git/head-checkout/memory/memory-room.mts';
import { isSnapshotWorktreeEntry } from '../../../tooling/cache-folder/snapshot-worktree.mts';
import { startCheckoutAhead } from './checkout-ahead.mts';

const TINY = { bytes: 4096, files: 1 };
const hasNoRoom = hostRefusal() !== undefined || sizeRefusal(TINY) !== undefined;
const temporaryRoot = temporaryRootMaker('nitpicker-checkout-ahead-');
const { createGitRepository } = useGitFixtures();

function dirtyProject() {
  const repository = createGitRepository({ '.gitignore': 'out/\n', 'src/a.ts': 'a\n' });
  writeFiles(repository.root, { 'src/a.ts': 'changed\n', 'src/new.ts': 'new\n' });
  const projectRoot = path.join(repository.root, 'src');
  const environment = { XDG_CACHE_HOME: temporaryRoot() };
  return {
    repository,
    request: {
      projectRoot,
      outputRoot: path.join(repository.root, 'out'),
      environment,
      onDisk: 'the test asks for it',
    },
    reusedRoot: () => {
      const worktree = addReusableHeadWorktree(repository.root, {
        commitSha: repository.baseSha,
        directoryName: 'head',
        environment,
      });
      worktree.remove();
      return worktree.worktreeRoot;
    },
  };
}

describe('the head checkout that starts beside the policy work', () => {
  it('holds the same commit, stamp and files as one made after it', async () => {
    const { request, reusedRoot } = dirtyProject();
    const ahead = await startCheckoutAhead(request)?.take();

    expect(ahead?.captured).toEqual(captureSnapshot(request.projectRoot, captureWorkingTree));
    expect(ahead?.stamp.workingTree).toBe(runStamp(request).workingTree);
    const root = ahead?.worktree?.worktreeRoot ?? '';
    expect(readFileSync(path.join(root, 'src/a.ts'), 'utf8')).toBe('changed\n');
    expect(readFileSync(path.join(root, 'src/new.ts'), 'utf8')).toBe('new\n');
    ahead?.worktree?.remove();
    expect(reusedRoot()).toBe(root);
  });

  it.skipIf(hasNoRoom)(
    'is in memory for a run that keeps nothing, which takes it out of the memory for the checks',
    async () => {
      const { request } = dirtyProject();
      const lines: string[] = [];
      const environment: NodeJS.ProcessEnv = { NITPICKER_RUN_MEMORY_MB: '1000000' };
      const whole = runMemoryMegabytes(undefined, environment);
      const ahead = await startCheckoutAhead({
        ...request,
        environment,
        onDisk: undefined,
        trace: (line) => lines.push(line),
      })?.take();

      const root = ahead?.worktree?.worktreeRoot ?? '';
      const files = ['src/a.ts', 'src/new.ts'].map((file) =>
        readFileSync(path.join(root, file), 'utf8'),
      );
      expect([files, isSnapshotWorktreeEntry(root)]).toEqual([['changed\n', 'new\n'], true]);
      expect(lines).toEqual([`head checkout in memory: ${root}, 1 MB`]);
      expect(environment).toEqual({ NITPICKER_RUN_MEMORY_MB: String(whole - 1) });
      expect(ahead?.worktree?.remove()).toBeUndefined();
      expect(existsSync(path.dirname(root))).toBe(false);
    },
  );

  it('gives its folder back when the run ends before the checks', async () => {
    const { request, reusedRoot } = dirtyProject();
    const freeRoot = reusedRoot();

    await startCheckoutAhead(request)?.cancel();

    expect(reusedRoot()).toBe(freeRoot);
  });

  it('leaves a checkout that fails to the normal path', async () => {
    const { repository, request, reusedRoot } = dirtyProject();
    const freeRoot = reusedRoot();
    const ahead = startCheckoutAhead({ ...request, projectRoot: repository.root });
    rmSync(path.join(repository.root, '.git', 'HEAD'));

    expect(await ahead?.take()).toBeUndefined();
    expect(existsSync(freeRoot)).toBe(true);
  });

  it('does not start while the report folder of an earlier run would be captured', () => {
    const { repository, request } = dirtyProject();
    writeFiles(repository.root, { 'reports/report.json': '{}\n' });

    expect(
      startCheckoutAhead({ ...request, outputRoot: path.join(repository.root, 'reports') }),
    ).toBeUndefined();
  });
});
