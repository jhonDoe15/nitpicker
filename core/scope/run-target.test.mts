import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useGitFixtures } from '../diff/git/test-support/git-repository.mts';
import { resolveRunTarget } from './run-target.mts';

const git = useGitFixtures();

afterEach(() => {
  vi.restoreAllMocks();
});

describe('the project and paths a run targets', () => {
  it('reads paths from the folder the process runs in when none is given', () => {
    const { root } = git.createGitRepository(
      { 'package.json': '{}\n', 'src/a.ts': 'export {};\n' },
      { prefix: 'nitpicker-target-' },
    );
    vi.spyOn(process, 'cwd').mockReturnValue(path.join(root, 'src'));

    const target = resolveRunTarget({ options: { paths: ['a.ts'] }, missingPathHint: () => '' });

    expect(target).toStrictEqual({ currentProjectRoot: root, scope: { paths: ['src/a.ts'] } });
  });
});
