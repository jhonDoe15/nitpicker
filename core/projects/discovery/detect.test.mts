import { describe, expect, it } from 'vitest';
import type { NitpickerConfig } from '../../../shared/values/config-types.mts';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { detectProjects, undeclaredProjects } from './detect.mts';
import { listRepositoryFiles } from './repository-files.mts';

const git = useGitFixtures();

function detect(files: Record<string, string>, rootConfig: NitpickerConfig = {}) {
  const { root } = git.createGitRepository(files, { prefix: 'nitpicker-detect-' });
  const detected = detectProjects({ root, rootConfig });
  const undeclared = undeclaredProjects({
    root,
    files: listRepositoryFiles(root),
    projects: detected.entries,
    exclude: rootConfig.exclude,
  });
  return {
    ...detected,
    paths: detected.entries.map(({ path }) => path),
    origins: [...new Set(detected.entries.map(({ origin }) => origin))],
    undeclared: undeclared.map(({ path, origin }) => `${path} (${origin})`),
  };
}

function MANIFEST(name: string, extra: object = {}): string {
  return JSON.stringify({ name, version: '1.0.0', ...extra });
}

describe('a repository with one project', () => {
  it('is not a monorepo', () => {
    expect(detect({ 'package.json': MANIFEST('solo'), 'src/a.ts': 'export {};\n' }).multiple).toBe(
      false,
    );
  });

  it.each([
    ['Gradle', { 'settings.gradle': '', 'app/build.gradle': '' }],
    ['Maven', { 'pom.xml': '<project/>', 'module-a/pom.xml': '<project/>' }],
    ['Python', { 'pyproject.toml': '[project]\nname = "solo"\n' }],
  ])('is not one for a lone %s project', (_build, files) => {
    expect(detect(files)).toEqual({
      declared: false,
      entries: [],
      multiple: false,
      paths: [],
      origins: [],
      undeclared: [],
    });
  });

  it('is not one for a package with an Android build and example Python projects', () => {
    const result = detect({
      'package.json': MANIFEST('app'),
      'src/a.ts': 'export {};\n',
      'android/build.gradle': '',
      'pyproject.toml': '[project]\nname = "lib"\n',
      'examples/demo/pyproject.toml': '[project]\nname = "demo"\n',
    });

    expect([result.multiple, result.undeclared]).toEqual([
      false,
      ['android (Gradle build)', 'examples/demo (Python project)'],
    ]);
  });

  it('is not one when the workspaces match no package', () => {
    const result = detect({ 'package.json': MANIFEST('root', { workspaces: ['packages/*'] }) });

    expect(result.declared).toBe(true);
    expect(result.multiple).toBe(false);
    expect(result.entries).toEqual([]);
  });
});

describe('JavaScript workspaces', () => {
  const workspaceFiles = {
    'packages/a/package.json': MANIFEST('a'),
    'packages/b/package.json': MANIFEST('b'),
    'tools/c/package.json': MANIFEST('c'),
    'packages/not-a-package/readme.md': 'x',
  };

  it('reads npm, Yarn and Bun workspaces from package.json', () => {
    const result = detect({
      ...workspaceFiles,
      'package.json': MANIFEST('root', { workspaces: ['packages/*', 'tools/c'] }),
    });

    expect(result.paths).toEqual(['packages/a', 'packages/b', 'tools/c']);
    expect(result.declared).toBe(true);
    expect(result.multiple).toBe(true);
    expect(result.origins).toEqual(['package.json workspaces']);
  });

  it('reads the Yarn workspaces object form and excluded packages', () => {
    const result = detect({
      ...workspaceFiles,
      'package.json': MANIFEST('root', { workspaces: { packages: ['packages/*', '!packages/b'] } }),
    });

    expect(result.paths).toEqual(['packages/a']);
  });

  it('reads pnpm-workspace.yaml', () => {
    const result = detect({
      ...workspaceFiles,
      'package.json': MANIFEST('root'),
      'pnpm-workspace.yaml': "packages:\n  - 'packages/*'\n  - '!packages/a'\n",
    });

    expect(result.paths).toEqual(['packages/b']);
    expect(result.origins).toEqual(['pnpm-workspace.yaml']);
  });

  it('adds the repository root when it has sources of its own', () => {
    const result = detect(
      {
        ...workspaceFiles,
        'package.json': MANIFEST('root', { workspaces: ['packages/*'] }),
        'src/main.ts': 'export {};\n',
      },
      { layout: { sourceRoots: ['src'] } },
    );

    expect(result.paths).toEqual(['.', 'packages/a', 'packages/b']);
  });

  it('leaves out a root that only holds the workspace manifest', () => {
    const result = detect({
      ...workspaceFiles,
      'package.json': MANIFEST('root', { workspaces: ['packages/*'] }),
    });

    expect(result.paths).not.toContain('.');
  });

  it('ignores a workspace file it cannot read', () => {
    const result = detect({
      ...workspaceFiles,
      'package.json': '{ broken',
      'pnpm-workspace.yaml': 'packages: [',
    });

    expect(result.declared).toBe(false);
    expect(result.multiple).toBe(false);
  });
});

describe('Python projects', () => {
  function PROJECT(name: string): string {
    return `[project]\nname = "${name}"\nversion = "0.1.0"\n`;
  }

  it('reads the members of a uv workspace and leaves out the excluded ones', () => {
    const result = detect({
      'pyproject.toml': '[tool.uv.workspace]\nmembers = ["libs/*"]\nexclude = ["libs/old"]\n',
      'libs/core/pyproject.toml': PROJECT('core'),
      'libs/cli/pyproject.toml': PROJECT('cli'),
      'libs/old/pyproject.toml': PROJECT('old'),
    });

    expect(result.paths).toEqual(['libs/cli', 'libs/core']);
    expect(result.origins).toEqual(['uv workspace']);
    expect(result.declared).toBe(true);
  });

  it('includes the root of a uv workspace that is itself a project', () => {
    const result = detect({
      'pyproject.toml': `${PROJECT('root')}\n[tool.uv.workspace]\nmembers = ["libs/*"]\n`,
      'libs/core/pyproject.toml': PROJECT('core'),
    });

    expect(result.paths).toEqual(['.', 'libs/core']);
  });

  it('keeps a Poetry root and members that use setup.py', () => {
    const result = detect({
      'pyproject.toml':
        '[tool.poetry]\nname = "root"\n\n[tool.uv.workspace]\nmembers = ["libs/*"]\n',
      'libs/legacy/setup.py': 'from setuptools import setup\n',
      'libs/cfg/setup.cfg': '[metadata]\nname = cfg\n',
    });

    expect(result.paths).toEqual(['.', 'libs/cfg', 'libs/legacy']);
  });

  it('does not split nested Python projects without a workspace, and names them', () => {
    const result = detect({
      'services/api/pyproject.toml': PROJECT('api'),
      'services/worker/pyproject.toml': PROJECT('worker'),
      'services/api/tests/fixtures/sample/pyproject.toml': PROJECT('sample'),
      'services/api/inner/pyproject.toml': PROJECT('inner'),
    });

    expect([result.declared, result.multiple, result.undeclared]).toEqual([
      false,
      false,
      ['services/api (Python project)', 'services/worker (Python project)'],
    ]);
  });

  it('ignores a pyproject.toml it cannot parse', () => {
    const result = detect({ 'pyproject.toml': '[project', 'a/pyproject.toml': PROJECT('a') });

    expect([result.multiple, result.undeclared]).toEqual([false, ['a (Python project)']]);
  });
});

describe('JVM builds', () => {
  it('treats a Gradle build with its subprojects as one project', () => {
    const result = detect({
      'settings.gradle': "include 'lib', 'app'",
      'lib/build.gradle': '',
      'app/build.gradle': '',
      'web/package.json': MANIFEST('web', { workspaces: [] }),
      'tools/py/pyproject.toml': '[project]\nname = "py"\n',
    });

    expect([result.multiple, result.undeclared]).toEqual([false, ['tools/py (Python project)']]);
  });

  it('names a Maven reactor and a Gradle build as one project each', () => {
    const result = detect({
      'services/billing/pom.xml': '<project><modules><module>core</module></modules></project>',
      'services/billing/core/pom.xml': '<project/>',
      'services/ledger/build.gradle.kts': '',
      'services/ledger/settings.gradle.kts': '',
    });

    expect(result.undeclared).toEqual([
      'services/billing (Maven build)',
      'services/ledger (Gradle build)',
    ]);
  });

  it('skips builds inside fixtures, test folders, test source-sets, resources and dependency folders', () => {
    const result = detect({
      'app/build.gradle': '',
      'app/src/test/fixtures/x/pom.xml': '<project/>',
      'app/src/dockerTest/projects/sample/build.gradle': '',
      'app/src/intTest/projects/sample/build.gradle.kts': '',
      'app/src/functionalTest/projects/sample/settings.gradle': '',
      'app/src/testFixtures/projects/sample/pom.xml': '<project/>',
      'app/src/main/resources/archetype/pom.xml': '<project/>',
      'testdata/sample/build.gradle': '',
      '__fixtures__/sample/pom.xml': '<project/>',
      '__tests__/sample/pyproject.toml': '[project]\nname = "sample"\n',
      'node_modules/dep/pom.xml': '<project/>',
      'tests/pom.xml': '<project/>',
      '.hidden/pom.xml': '<project/>',
    });

    expect(result.undeclared).toEqual(['app (Gradle build)']);
  });
});

describe('a mixed repository', () => {
  it('gates the workspace members and names the other projects', () => {
    const result = detect({
      'package.json': MANIFEST('root', { workspaces: ['web'] }),
      'web/package.json': MANIFEST('web'),
      'api/pyproject.toml': '[project]\nname = "api"\n',
      'svc/settings.gradle': '',
      'svc/app/build.gradle': '',
    });

    expect([result.paths, result.undeclared]).toEqual([
      ['web'],
      ['api (Python project)', 'svc (Gradle build)'],
    ]);
  });
});

describe('JavaScript and TypeScript folders under another project', () => {
  it.each([
    ['Gradle', { 'build.gradle': '' }],
    ['Maven', { 'pom.xml': '<project/>' }],
    ['Python', { 'pyproject.toml': '[project]\nname = "app"\n' }],
  ])('names a package with sources under a %s root', (_kind, top) => {
    const result = detect({
      ...top,
      'frontend/package.json': MANIFEST('frontend'),
      'frontend/src/index.ts': 'export {};\n',
      'e2e/package.json': MANIFEST('e2e'),
      'e2e/src/run.js': 'export {};\n',
      'tooling/package.json': MANIFEST('tooling'),
    });

    expect(result.undeclared).toEqual([
      'e2e (JavaScript package)',
      'frontend (TypeScript package)',
    ]);
  });

  it('skips fixture folders and folders the root config excludes', () => {
    const result = detect(
      {
        'build.gradle': '',
        'samples/web/package.json': MANIFEST('web'),
        'samples/web/src/index.ts': 'export {};\n',
        'evals/case/fixture/pom.xml': '<project/>',
        'web/package.json': MANIFEST('web'),
        'web/src/index.ts': 'export {};\n',
      },
      { exclude: ['samples/**'] },
    );

    expect(result.undeclared).toEqual(['web (TypeScript package)']);
  });
});

describe('Nx and Angular workspaces', () => {
  function nxProject(name: string, extra: object = {}): string {
    return JSON.stringify({ name, ...extra });
  }

  it('gates each Nx project.json folder', () => {
    const result = detect({
      'package.json': MANIFEST('root'),
      'nx.json': '{}',
      'apps/shop/project.json': nxProject('shop'),
      'apps/shop/src/main.ts': 'export {};\n',
      'apps/admin/project.json': nxProject('admin'),
      'libs/ui/project.json': nxProject('ui'),
      'libs/data/project.json': nxProject('data'),
    });

    expect([result.multiple, result.paths, result.origins]).toEqual([
      true,
      ['apps/admin', 'apps/shop', 'libs/data', 'libs/ui'],
      ['Nx project.json'],
    ]);
  });

  it('needs nx.json for project.json folders to count', () => {
    const result = detect({ 'package.json': MANIFEST('root'), 'apps/shop/project.json': '{}' });

    expect(result.multiple).toBe(false);
  });

  it('gates each Angular project with a folder of its own', () => {
    const angular = {
      projects: {
        shell: { root: '', sourceRoot: 'src' },
        shop: { root: 'projects/shop' },
        ui: { root: 'projects/ui/' },
      },
    };
    const result = detect({
      'package.json': MANIFEST('root'),
      'angular.json': JSON.stringify(angular),
      'src/main.ts': 'export {};\n',
      'projects/shop/src/main.ts': 'export {};\n',
      'projects/ui/src/index.ts': 'export {};\n',
    });

    expect([result.paths, result.origins]).toEqual([
      ['.', 'projects/shop', 'projects/ui'],
      ['repository root sources', 'angular.json'],
    ]);
  });
});

describe('Gradle composite builds', () => {
  const service = (folder: string, settings = 'settings.gradle'): Record<string, string> => ({
    [`${folder}/${settings}`]: '',
    [`${folder}/src/main/java/App.java`]: 'class App {}\n',
  });

  it('gates each included build with code as a project', () => {
    const result = detect({
      'settings.gradle': "includeBuild('services/orders')\nincludeBuild('services/users')\n",
      ...service('services/orders'),
      ...service('services/users', 'settings.gradle.kts'),
      'build-logic/settings.gradle': '',
      'build-logic/src/main/kotlin/Conventions.kt': 'class Conventions\n',
    });

    expect([result.paths, result.origins, result.undeclared]).toEqual([
      ['services/orders', 'services/users'],
      ['Gradle includeBuild'],
      [],
    ]);
  });

  it('keeps the top build a project when it includes subprojects too', () => {
    const result = detect({
      'settings.gradle': "include(':app')\nincludeBuild('services/orders')\n",
      'app/build.gradle': '',
      ...service('services/orders'),
    });

    expect(result.paths).toEqual(['.', 'services/orders']);
  });

  const HELPERS = [
    'includeBuild("tools/test-server")',
    'fun modules(vararg names: String) = names.forEach { include(it) }',
    'modules("server-core", "shared")',
    '',
  ].join('\n');

  it.each([
    [
      'a module with a build file',
      'server-core/build.gradle.kts',
      'server-core/common/io/Server.kt',
    ],
    ['a module without one', 'build.gradle.kts', 'shared/common/src/Shared.kt'],
    ['its own sources outside src/', 'build.gradle.kts', 'app/build.gradle.kts'],
  ])('keeps a top build whose includes it cannot read: %s', (_case, buildFile, source) => {
    const result = detect({
      'settings.gradle.kts': HELPERS,
      [buildFile]: '',
      [source]: 'class Server\n',
      'app/Main.kt': 'class Main\n',
      ...service('tools/test-server'),
    });

    expect(result.paths).toEqual(['.', 'tools/test-server']);
  });

  it('leaves out a top build whose only other code lies in separate builds', () => {
    const result = detect({
      'settings.gradle': "includeBuild('services/orders')\n",
      'build.gradle': '',
      'scripts/Release.kt': 'class Release\n',
      ...service('services/orders'),
      ...service('samples/demo'),
      'samples/demo/build.gradle': '',
    });

    expect([result.paths, result.undeclared]).toEqual([
      ['services/orders'],
      ['samples/demo (Gradle build)'],
    ]);
  });

  it('names a separate build under a top build that does not include it', () => {
    const result = detect({
      'settings.gradle': "include(':app')\n",
      'app/build.gradle': '',
      ...service('tools/generator'),
    });

    expect([result.multiple, result.undeclared]).toEqual([
      false,
      ['tools/generator (Gradle build)'],
    ]);
  });
});
