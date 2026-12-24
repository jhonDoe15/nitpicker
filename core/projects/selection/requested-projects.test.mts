import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { requestedProjects } from './requested-projects.mts';

const git = useGitFixtures();

function request(requested: readonly string[]) {
  const root = git.temporaryRoot('nitpicker-requested-');
  writeFiles(root, {
    'web/package.json': '{"name":"api"}',
    'api/package.json': '{"name":"backend-service"}',
    'broken/package.json': '{',
    'one/package.json': '{"name":"twin"}',
    'two/package.json': '{"name":"twin"}',
  });
  const projects = ['web', 'api', 'broken', 'one', 'two'].map((folder) => ({
    path: folder,
    folder,
    absolute: path.join(root, folder),
    repoPath: folder,
    overlay: undefined,
    preset: 'typescript',
    sharedFiles: [],
  }));
  return requestedProjects({ projects, requested, root, workingDirectory: root });
}

const UNKNOWN = (value: string, hint: string) =>
  `--project ${value} matches no project of this repository by folder, folder from the ` +
  `current one, or package name. ${hint}`;

describe('the projects --project names', () => {
  it('refuses a value that is one folder and another package name', () => {
    expect(() => request(['api'])).toThrow(
      new Error(
        '--project api names more than one project: api (path) and web (name). ' +
          'Give the project folder from the top of the monorepo instead.',
      ),
    );
  });

  it('refuses a name two folders share', () => {
    expect(() => request(['twin'])).toThrow(
      '--project twin names more than one project: one (name) and two (name). ',
    );
  });

  it('suggests names that hold the value or are a few edits away', () => {
    expect(() => request(['service'])).toThrow(
      new Error(UNKNOWN('service', 'Closest: backend-service. nitpicker projects lists them all.')),
    );
    expect(() => request(['zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz'])).toThrow(
      new Error(
        UNKNOWN('zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz', 'nitpicker projects lists the projects.'),
      ),
    );
  });
});
