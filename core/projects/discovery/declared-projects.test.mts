import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import type { ProjectEntry } from '../project-types.mts';
import { resolveDeclaredProjects } from './declared-projects.mts';
import {
  directoriesWith,
  isInside,
  isSkippedLocation,
  listRepositoryFiles,
  outermost,
} from './repository-files.mts';

const git = useGitFixtures();

function repository(files: Record<string, string>): string {
  return git.createGitRepository(files, { prefix: 'nitpicker-declared-' }).root;
}

function resolve(root: string, entries: readonly ProjectEntry[]): ProjectEntry[] {
  return resolveDeclaredProjects({ root, entries, files: listRepositoryFiles(root) });
}

describe('the projects a config lists', () => {
  const files = {
    'web/package.json': '{}',
    'services/api/pyproject.toml': '',
    'services/jobs/pom.xml': '',
    'services/notes/readme.md': '',
    'tools/x/nitpicker.config.json': '{}',
  };

  it('keeps folders as listed, with their preset', () => {
    const root = repository(files);

    expect(resolve(root, [{ path: 'web' }, { path: 'services/api', preset: 'python' }])).toEqual([
      { path: 'web', origin: 'nitpicker.config.json "projects"' },
      { path: 'services/api', preset: 'python', origin: 'nitpicker.config.json "projects"' },
    ]);
  });

  it('expands a glob to the folders that look like projects', () => {
    const root = repository(files);

    expect(resolve(root, [{ path: 'services/*', preset: 'java' }]).map(({ path: p }) => p)).toEqual(
      ['services/api', 'services/jobs'],
    );
    expect(resolve(root, [{ path: 'services/*' }])[0]).not.toHaveProperty('preset');
  });

  it('finds Go modules under a glob', () => {
    const root = repository({
      'services/billing/go.mod': 'module example.com/billing\n',
      'services/billing/tools/go.mod': 'module example.com/billing/tools\n',
      'services/notes/readme.md': '',
    });

    expect(resolve(root, [{ path: 'services/**' }]).map(({ path: p }) => p)).toEqual([
      'services/billing',
    ]);
  });

  it('gives the members of a listed workspace the preset and settings of its entry', () => {
    const root = repository({
      'tools/package.json': JSON.stringify({ workspaces: ['packages/*'] }),
      'tools/packages/a/package.json': '{"name":"a"}',
      'tools/packages/b/package.json': '{"name":"b"}',
    });
    const settings = { disable: ['coverage'] };

    expect(resolve(root, [{ path: 'tools', preset: 'typescript', settings }])).toEqual([
      {
        path: 'tools/packages/a',
        preset: 'typescript',
        settings,
        origin: 'tools/package.json',
        workspace: 'tools',
      },
      {
        path: 'tools/packages/b',
        preset: 'typescript',
        settings,
        origin: 'tools/package.json',
        workspace: 'tools',
      },
    ]);
  });

  it('lists a folder once when two entries reach it', () => {
    const root = repository(files);

    expect(
      resolve(root, [{ path: 'services/api' }, { path: 'services/*' }]).map(({ path: p }) => p),
    ).toEqual(['services/api', 'services/jobs']);
  });

  it('keeps a Gradle build whole under ** and finds Python projects by any project file', () => {
    const root = repository({
      'apps/android/settings.gradle': '',
      'apps/android/build.gradle': '',
      'apps/android/app/build.gradle': '',
      'apps/android/app/src/a.gradle': '',
      'apps/tool/setup.py': '',
      'apps/cli/setup.cfg': '',
      'apps/env/Pipfile': '',
      'apps/script/requirements.txt': '',
    });

    expect(resolve(root, [{ path: 'apps/**' }]).map(({ path: p }) => p)).toEqual([
      'apps/android',
      'apps/cli',
      'apps/env',
      'apps/script',
      'apps/tool',
    ]);
  });

  it('matches the separate builds of a Gradle composite, which are no modules of the top build', () => {
    const root = repository({
      'settings.gradle': "includeBuild('services/orders')\nincludeBuild('services/users')\n",
      'services/orders/settings.gradle': '',
      'services/orders/build.gradle': '',
      'services/orders/core/build.gradle': '',
      'services/users/settings.gradle.kts': '',
    });

    expect(resolve(root, [{ path: 'services/*' }]).map(({ path: p }) => p)).toEqual([
      'services/orders',
      'services/users',
    ]);
  });

  it('treats a Maven folder as a module only when an enclosing pom.xml lists it', () => {
    const root = repository({
      'pom.xml':
        '<project><profiles><profile><modules><module>libs/a</module></modules></profile></profiles></project>',
      'libs/a/pom.xml': '<project/>',
      'libs/b/pom.xml': '<project/>',
    });

    expect(resolve(root, [{ path: 'libs/*' }]).map(({ path: p }) => p)).toEqual(['libs/b']);
  });

  it('refuses a folder that does not exist or is a file', () => {
    const root = repository(files);

    expect(() => resolve(root, [{ path: 'missing' }])).toThrow(
      `"projects" lists missing, which is not a folder under ${root}`,
    );
    expect(() => resolve(root, [{ path: 'web/package.json' }])).toThrow('is not a folder');
  });

  it('refuses a glob that matches nothing and says what it looks for', () => {
    const root = repository(files);

    expect(() => resolve(root, [{ path: 'apps/*' }])).toThrow(
      new Error(
        'nitpicker.config.json: "projects" entry apps/* matches no folder with a package.json, ' +
          'Nx project.json, Python project file, Cargo.toml, go.mod, build file or ' +
          'nitpicker.config.json that is not a module of another Gradle or Maven build',
      ),
    );
  });
});

describe('repository file helpers', () => {
  it('lists tracked and untracked files but not ignored ones', () => {
    const root = repository({ '.gitignore': 'ignored/\n', 'a.txt': '', 'ignored/b.txt': '' });

    expect(listRepositoryFiles(root).toSorted()).toEqual(['.gitignore', 'a.txt']);
  });

  it('finds the folders that hold a marker file that exists', () => {
    const root = repository({
      'a/pom.xml': '',
      'a/b/pom.xml': '',
      'c/readme.md': '',
      'build.gradle': '',
    });

    expect(directoriesWith(root, listRepositoryFiles(root), ['pom.xml', 'build.gradle'])).toEqual([
      '.',
      'a',
      'a/b',
    ]);
    expect(directoriesWith(path.join(root, 'a'), ['pom.xml', 'gone/pom.xml'], ['pom.xml'])).toEqual(
      ['.'],
    );
  });

  it('knows whether a folder is inside another', () => {
    expect(isInside('a/b', 'a')).toBe(true);
    expect(isInside('a', 'a')).toBe(true);
    expect(isInside('ab', 'a')).toBe(false);
    expect(isInside('a', '.')).toBe(true);
  });

  it('skips hidden, dependency, build, fixture, test source-set and resource locations', () => {
    expect(isSkippedLocation('services/api')).toBe(false);
    expect(isSkippedLocation('.')).toBe(false);
    expect(isSkippedLocation('app/src/main/java')).toBe(false);
    expect(isSkippedLocation('a/.cache')).toBe(true);
    expect(isSkippedLocation('a/node_modules/b')).toBe(true);
    expect(isSkippedLocation('a/tests')).toBe(true);
    expect(isSkippedLocation('a/testdata/demo')).toBe(true);
    expect(isSkippedLocation('a/__fixtures__/demo')).toBe(true);
    expect(isSkippedLocation('a/__tests__/demo')).toBe(true);
    expect(isSkippedLocation('a/testFixtures/demo')).toBe(true);
    expect(isSkippedLocation('a/src/dockerTest/projects/demo')).toBe(true);
    expect(isSkippedLocation('a/src/intTest/projects/demo')).toBe(true);
    expect(isSkippedLocation('a/src/functionalTest/demo')).toBe(true);
    expect(isSkippedLocation('a/src/integrationTests/demo')).toBe(true);
    expect(isSkippedLocation('a/src/testFixtures/demo')).toBe(true);
    expect(isSkippedLocation('a/src/main/resources/templates')).toBe(true);
    expect(isSkippedLocation('a/src/test/resources/templates')).toBe(true);
  });

  it('keeps the outermost folders, and the root only when it holds the rest', () => {
    expect(outermost(['.', 'a', 'a/b', 'c'])).toEqual(['.', 'a', 'c']);
    expect(outermost(['.', 'a', 'a/b', 'c'], { rootContainsAll: true })).toEqual(['.']);
  });
});

describe('a listed workspace whose root is a member', () => {
  it('keeps the folder of the entry for it', () => {
    const root = repository({
      'apps/package.json': '{"workspaces":[".","web"]}',
      'apps/src/a.ts': '',
      'apps/web/package.json': '{}',
    });

    expect(resolve(root, [{ path: 'apps' }]).map(({ path: folder }) => folder)).toEqual([
      'apps',
      'apps/web',
    ]);
  });
});
