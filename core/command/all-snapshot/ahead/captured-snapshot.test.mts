import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../diff/git/test-support/git-repository.mts';
import { captureSnapshot } from './captured-snapshot.mts';

const { createGitRepository } = useGitFixtures();

describe('captureSnapshot', () => {
  it('hands the repository and its commit to the capture it is given', () => {
    const { root, baseSha } = createGitRepository({ 'web/a.ts': '' });
    const seen: unknown[] = [];
    const capture = (...given: readonly string[]) => {
      seen.push(given);
      return 'captured';
    };

    const captured = captureSnapshot(path.join(root, 'web'), { capture });

    expect(captured).toEqual({
      repositoryRoot: root,
      relativeProjectPath: 'web',
      capturedSha: 'captured',
    });
    expect(seen).toEqual([[root, baseSha]]);
  });

  it('takes both from the shared checkout without asking git', () => {
    const shared = { repositoryRoot: '/no/repository', commitSha: 'shared' };

    expect(captureSnapshot('/no/repository/web', { shared })).toEqual({
      repositoryRoot: '/no/repository',
      relativeProjectPath: 'web',
      capturedSha: 'shared',
    });
  });
});
