import { realpathSync } from 'node:fs';
import path from 'node:path';
import { assertHasCommit } from '../../../diff/git/repository/base-ref.mts';
import { runGit } from '../../../diff/git/repository/command.mts';

export type Capture = (repositoryRoot: string, headSha: string) => unknown;

export type CapturedSnapshot = {
  readonly repositoryRoot: string;
  readonly relativeProjectPath: string;
  readonly capturedSha: unknown;
};

export function captureSnapshot(currentProjectRoot: string, capture: Capture): CapturedSnapshot {
  const repositoryRoot = realpathSync(
    runGit(currentProjectRoot, ['rev-parse', '--show-toplevel']).trim(),
  );
  const relativeProjectPath = path.relative(repositoryRoot, currentProjectRoot) || '.';
  assertHasCommit(repositoryRoot);
  const headSha = runGit(repositoryRoot, ['rev-parse', 'HEAD^{commit}']).trim();
  const capturedSha = capture(repositoryRoot, headSha);
  return { repositoryRoot, relativeProjectPath, capturedSha };
}
