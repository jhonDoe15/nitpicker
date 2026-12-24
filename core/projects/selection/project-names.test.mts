import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { projectNames } from './project-names.mts';

const git = useGitFixtures();

describe('the package names of a folder', () => {
  it('takes none from a manifest that is not JSON', () => {
    const root = git.temporaryRoot('nitpicker-names-');
    writeFiles(root, { 'package.json': '{', 'settings.gradle': 'rootProject.name = "app"' });

    expect(projectNames(root)).toEqual(['app']);
  });
});
