import { realpathSync } from 'node:fs';
import path from 'node:path';
import { assertHasCommit } from '../../../diff/git/repository/base-ref.mts';
import { captureWorkingTree } from '../../../diff/git/repository/git.mts';
import { runGit } from '../../../diff/git/repository/command.mts';
import type { SharedWorktree } from '../../../diff/comparison/snapshots/run-types.mts';

type Capture = (repositoryRoot: string, headSha: string) => unknown;

export type CapturedSnapshot = {
  readonly repositoryRoot: string;
  readonly relativeProjectPath: string;
  readonly capturedSha: unknown;
};

function isCapture(value: unknown): value is Capture {
  return typeof value === 'function';
}

function captureOf(capture: unknown): Capture {
  return isCapture(capture) ? capture : captureWorkingTree;
}

type SharedCapture = Pick<SharedWorktree, 'repositoryRoot' | 'commitSha'>;

function projectIn(repositoryRoot: string, currentProjectRoot: string): string {
  return path.relative(repositoryRoot, currentProjectRoot) || '.';
}

/** Takes the repository and the commit from the checkout that the projects of a run share, when there is one. */
export function captureSnapshot(
  currentProjectRoot: string,
  { capture, shared }: { readonly capture?: unknown; readonly shared?: SharedCapture | undefined },
): CapturedSnapshot {
  if (shared !== undefined) {
    return {
      repositoryRoot: shared.repositoryRoot,
      relativeProjectPath: projectIn(shared.repositoryRoot, currentProjectRoot),
      capturedSha: shared.commitSha,
    };
  }
  const repositoryRoot = realpathSync(
    runGit(currentProjectRoot, ['rev-parse', '--show-toplevel']).trim(),
  );
  const relativeProjectPath = projectIn(repositoryRoot, currentProjectRoot);
  assertHasCommit(repositoryRoot);
  const headSha = runGit(repositoryRoot, ['rev-parse', 'HEAD^{commit}']).trim();
  const capturedSha = captureOf(capture)(repositoryRoot, headSha);
  return { repositoryRoot, relativeProjectPath, capturedSha };
}
