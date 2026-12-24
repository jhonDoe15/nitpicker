import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { angularWorkspace } from './javascript-workspaces.mts';

const git = useGitFixtures();

describe('the members of an Angular workspace', () => {
  it('are the project roots that are folders inside it', () => {
    const top = git.temporaryRoot('nitpicker-angular-');
    writeFiles(top, {
      'outside/a': '',
      'ws/angular.json': JSON.stringify({
        projects: {
          a: { root: './apps/a/' },
          b: { root: 7 },
          c: { root: '../outside' },
          d: { root: 'missing' },
        },
      }),
      'ws/apps/a/x': '',
    });

    expect(angularWorkspace(`${top}/ws`)).toEqual({
      declared: true,
      members: [{ path: 'apps/a', origin: 'angular.json' }],
    });
  });
});
