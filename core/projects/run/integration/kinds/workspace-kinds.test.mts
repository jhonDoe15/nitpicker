import { existsSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../diff/git/test-support/fixture-files.mts';
import { fakeAnalyzer } from '../../../../command/test-support/cli-harness.mts';
import {
  projectFiles,
  useMonorepoFixtures,
  violation,
  type MonorepoRun,
} from '../../test-support/monorepo-harness.mts';
import { manifest } from '../../test-support/package-manifest.mts';
import { loadLanguages, DEFAULT_PRESET } from '../../../../languages/language-table.mts';

await loadLanguages(['java', 'python', 'go', 'rust']);

const { repository, run } = useMonorepoFixtures();

function statuses(result: MonorepoRun) {
  return Object.fromEntries(
    result.json('summary.json').projects.map(({ path: project, status }) => [project, status]),
  );
}

function nestedWorkspace(
  declaration: Record<string, string>,
  extra: Record<string, string> = {},
): string {
  return repository({
    'nitpicker.config.json': JSON.stringify({ projects: ['frontend', 'backend'] }),
    ...declaration,
    ...projectFiles('frontend/packages/a', {
      'package.json': manifest('a'),
      'src/index.ts': 'export {};\n',
    }),
    ...projectFiles('frontend/packages/b', {
      'package.json': manifest('b', { a: 'workspace:*' }),
      'src/index.ts': 'export {};\n',
    }),
    ...projectFiles('frontend/packages/c', {
      'package.json': manifest('c'),
      'src/index.ts': 'export {};\n',
    }),
    ...projectFiles('backend', { 'pyproject.toml': '[project]\nname = "api"\n', 'src/b.py': '' }),
    ...extra,
  });
}

const PNPM = {
  'frontend/package.json': JSON.stringify({ name: 'frontend', private: true }),
  'frontend/pnpm-workspace.yaml': 'packages:\n  - packages/*\n',
};
const NPM = {
  'frontend/package.json': JSON.stringify({ name: 'frontend', workspaces: ['packages/*'] }),
};

describe('a listed folder that declares a workspace', () => {
  it.each([
    ['pnpm', PNPM, 'frontend/pnpm-workspace.yaml'],
    ['npm', NPM, 'frontend/package.json'],
  ])(
    'stands for the %s workspace members and runs the dependents of a change',
    async (_, files, from) => {
      const root = nestedWorkspace(files);
      writeFiles(root, { 'frontend/packages/a/src/index.ts': 'export const a = 1;\n' });

      const result = await run(root, ['--details']);

      expect(result.plan.split('\n')).toEqual([
        `Monorepo: 4 projects listed in "projects" of nitpicker.config.json (3 from ${from}).`,
        '  run  frontend/packages/a (typescript): 1 changed file',
        '  run  frontend/packages/b (typescript): depends on frontend/packages/a',
        '  skip frontend/packages/c (typescript): no changed files',
        '  skip backend (python): no changed files',
      ]);
      expect(result.exitCode).toBe(0);
    },
  );

  it('runs every member when the workspace lockfile changes', async () => {
    const root = nestedWorkspace(PNPM, { 'frontend/pnpm-lock.yaml': "lockfileVersion: '9.0'\n" });
    writeFiles(root, { 'frontend/pnpm-lock.yaml': "lockfileVersion: '9.0'\n\n" });

    expect(statuses(await run(root))).toEqual({
      'frontend/packages/a': 'passed',
      'frontend/packages/b': 'passed',
      'frontend/packages/c': 'passed',
      backend: 'skipped',
    });
  });

  it('stays one project with "expand": false', async () => {
    const root = nestedWorkspace(PNPM, {
      'nitpicker.config.json': JSON.stringify({
        projects: [{ path: 'frontend', expand: false }, 'backend'],
      }),
    });

    expect(Object.keys(statuses(await run(root)))).toEqual(['frontend', 'backend']);
  });
});

function nxRepository(extra: Record<string, string> = {}): string {
  const nxProject = (name: string, implicitDependencies: readonly string[] = []): string =>
    JSON.stringify({ name, implicitDependencies });
  return repository({
    'package.json': JSON.stringify({ name: 'root', private: true }),
    'nx.json': '{}',
    ...projectFiles('apps/shop', {
      'project.json': nxProject('shop', ['ui']),
      'src/main.ts': 'export {};\n',
    }),
    ...projectFiles('apps/admin', {
      'project.json': nxProject('admin', ['data']),
      'src/main.ts': 'export {};\n',
    }),
    ...projectFiles('libs/ui', { 'project.json': nxProject('ui'), 'src/index.ts': 'export {};\n' }),
    ...projectFiles('libs/data', {
      'project.json': nxProject('data'),
      'src/index.ts': 'export {};\n',
    }),
    ...extra,
  });
}

describe('an Nx workspace', () => {
  it('gates each project from the top and runs the dependents of a changed lib', async () => {
    const root = nxRepository();
    writeFiles(root, { 'libs/ui/src/index.ts': 'export const ui = 1;\n' });

    const result = await run(root, ['--details']);

    expect(result.plan.split('\n')).toEqual([
      'Monorepo: 4 projects detected (Nx project.json). ' +
        'List them in "projects" of nitpicker.config.json to choose them; ' +
        '"projects": [] keeps this repository one project.',
      '  skip apps/admin (typescript): no changed files',
      '  run  apps/shop (typescript): depends on libs/ui',
      '  skip libs/data (typescript): no changed files',
      '  run  libs/ui (typescript): 1 changed file',
    ]);
    expect(result.exitCode).toBe(0);
  });

  it('matches project.json folders with a "projects" glob', async () => {
    const root = nxRepository({
      'nitpicker.config.json': JSON.stringify({ projects: ['apps/*', 'libs/*'] }),
    });

    expect(Object.keys(statuses(await run(root)))).toEqual([
      'apps/admin',
      'apps/shop',
      'libs/data',
      'libs/ui',
    ]);
  });
});

describe('an Angular workspace', () => {
  it('gates each project of angular.json from the top', async () => {
    const angular = { projects: { shop: { root: 'projects/shop' }, ui: { root: 'projects/ui' } } };
    const root = repository({
      'package.json': JSON.stringify({ name: 'root', private: true }),
      'angular.json': JSON.stringify(angular),
      ...projectFiles('projects/shop', { 'src/main.ts': 'export {};\n' }),
      ...projectFiles('projects/ui', { 'src/index.ts': 'export {};\n' }),
    });
    writeFiles(root, { 'projects/ui/src/index.ts': 'export const ui = 1;\n' });

    expect(statuses(await run(root))).toEqual({
      'projects/shop': 'skipped',
      'projects/ui': 'passed',
    });
  });
});

describe('a Gradle composite build of services', () => {
  it('gates each included service from the top without a config and runs only the changed one', async () => {
    const root = repository({
      'settings.gradle': "includeBuild('services/orders')\nincludeBuild('services/users')\n",
      ...projectFiles('services/orders', {
        'settings.gradle': '',
        'src/main/java/Orders.java': 'class Orders {}\n',
      }),
      ...projectFiles('services/users', {
        'settings.gradle': '',
        'src/main/java/Users.java': 'class Users {}\n',
      }),
    });
    writeFiles(root, { 'services/users/src/main/java/Users.java': 'class Users { }\n' });

    expect(statuses(await run(root, [], { workingDirectory: root }))).toEqual({
      'services/orders': 'skipped',
      'services/users': 'passed',
    });

    const member = await run(root, [], { workingDirectory: path.join(root, 'services/users') });
    expect(member.exitCode).toBe(0);
    expect(member.plan).toBe('');
  });
});

describe('a Cargo workspace without a config', () => {
  it('gates each member from the top and runs a single member from inside its folder', async () => {
    const root = repository({
      'Cargo.toml': '[workspace]\nmembers = ["crates/*"]\n',
      ...projectFiles('crates/core', {
        'Cargo.toml': '[package]\nname = "core"\nversion = "0.1.0"\n',
        'src/lib.rs': 'pub fn core() {}\n',
      }),
      ...projectFiles('crates/cli', {
        'Cargo.toml': '[package]\nname = "cli"\nversion = "0.1.0"\n',
        'src/main.rs': 'fn main() {}\n',
      }),
    });
    writeFiles(root, { 'crates/cli/src/main.rs': 'fn main() { }\n' });

    expect(statuses(await run(root, [], { workingDirectory: root }))).toEqual({
      'crates/cli': 'passed',
      'crates/core': 'skipped',
    });

    const member = await run(root, [], { workingDirectory: path.join(root, 'crates/cli') });
    expect(member.exitCode).toBe(0);
    expect(member.plan).toBe('');
  });
});

describe('one folder gated by two presets', () => {
  function jhipster() {
    return repository({
      'nitpicker.config.json': JSON.stringify({
        projects: [
          { path: '.', preset: 'java' },
          { path: '.', preset: DEFAULT_PRESET },
        ],
      }),
      ...projectFiles('.', {
        'pom.xml': '<project/>\n',
        'package.json': '{"name":"shop","version":"1.0.0"}\n',
        'src/main/java/Shop.java': 'class Shop {}\n',
        'src/main/webapp/app/main.ts': 'export {};\n',
      }),
    });
  }

  it('runs each preset for the files of its language, with its own reports', async () => {
    const root = jhipster();
    writeFiles(root, {
      'src/main/java/Shop.java': 'class Shop { }\n',
      'src/main/webapp/app/main.ts': 'export const changed = 1;\n',
    });

    const result = await run(root);

    expect(result.headings).toEqual(['== .@java (java) ==', '== .@typescript (typescript) ==']);
    expect(statuses(result)).toEqual({ '.@java': 'passed', '.@typescript': 'passed' });
    expect(result.exitCode).toBe(0);
    expect(existsSync(path.join(result.reports, '_root@java', 'summary.json'))).toBe(true);
    expect(existsSync(path.join(result.reports, '_root@typescript', 'summary.json'))).toBe(true);
  });

  it('runs only the preset of the changed language', async () => {
    const root = jhipster();
    writeFiles(root, { 'src/main/webapp/app/main.ts': 'export const changed = 1;\n' });

    expect(statuses(await run(root))).toEqual({ '.@java': 'skipped', '.@typescript': 'passed' });
  });

  it('runs the repository-wide checks once, in the first entry of the folder', async () => {
    const root = jhipster();
    writeFiles(root, {
      'src/main/java/Shop.java': 'class Shop { }\n',
      'src/main/webapp/app/main.ts': 'export const changed = 1;\n',
    });

    const result = await run(root, [], {
      analyzers: [fakeAnalyzer(), fakeAnalyzer('repository-hygiene')],
    });
    const tools = (report: string) =>
      result.json(`${report}/summary.json`).tools.map(({ name }) => name);

    expect(tools('_root@java')).toEqual(['fake-quality-analyzer', 'repository-hygiene']);
    expect(tools('_root@typescript')).toEqual(['fake-quality-analyzer']);
  });

  it('refuses one folder twice without two presets', async () => {
    const root = repository({
      'nitpicker.config.json': JSON.stringify({ projects: ['.', { path: '.', preset: 'java' }] }),
      ...projectFiles('.', { 'pom.xml': '<project/>\n' }),
    });

    expect((await run(root)).err).toBe(
      'nitpicker failed: nitpicker.config.json: "projects" lists . twice. ' +
        'To gate one folder with two presets, give each entry its own "preset"\n',
    );
  });
});

describe('TypeScript projects wired through tsconfig paths', () => {
  it('runs the app that imports a changed library and says why', async () => {
    const root = repository({
      'package.json': JSON.stringify({ name: 'root', workspaces: ['apps/*', 'libs/*'] }),
      'tsconfig.base.json': JSON.stringify({
        compilerOptions: {
          types: [],
          lib: ['ES2022'],
          baseUrl: '.',
          paths: { '@acme/ui': ['libs/ui/src/index.ts'] },
        },
      }),
      ...projectFiles('apps/web', {
        'package.json': manifest('web'),
        'tsconfig.json': JSON.stringify({ extends: '../../tsconfig.base.json' }),
        'src/main.ts': "export { button } from '@acme/ui';\n",
      }),
      ...projectFiles('libs/ui', {
        'package.json': manifest('ui'),
        'src/index.ts': 'export const button = 1;\n',
      }),
    });
    writeFiles(root, { 'libs/ui/src/index.ts': 'export const button = 2;\n' });

    expect((await run(root)).plan.split('\n').slice(1)).toEqual([
      '  run  apps/web (typescript): depends on libs/ui (tsconfig paths)',
      '  run  libs/ui (typescript): 1 changed file',
    ]);
  });
});

describe('a project that is new in the change', () => {
  it('starts from an empty base instead of analyzing a folder the base does not have', async () => {
    const root = repository({
      'nitpicker.config.json': JSON.stringify({ projects: ['services/*'] }),
      ...projectFiles('services/orders', { 'pyproject.toml': '[project]\nname = "orders"\n' }),
    });
    writeFiles(root, {
      ...projectFiles('services/users', { 'pyproject.toml': '[project]\nname = "users"\n' }),
      'services/users/src/a.ts': violation('new-project'),
    });

    const result = await run(root);

    expect(statuses(result)).toEqual({ 'services/orders': 'skipped', 'services/users': 'failed' });
    expect(result.json('services/users/new-findings.json')).toHaveLength(1);
    expect(result.out).not.toContain('tool error');
  });
});

describe('JVM projects that depend on each other by coordinates', () => {
  it('runs the Maven service when the library it depends on changes', async () => {
    const pom = (artifact: string, dependencies = ''): string =>
      `<project><groupId>com.acme</groupId><artifactId>${artifact}</artifactId>` +
      `<dependencies>${dependencies}</dependencies></project>\n`;
    const root = repository({
      'nitpicker.config.json': JSON.stringify({ projects: ['libs/*', 'services/*'] }),
      ...projectFiles('libs/common', { 'pom.xml': pom('common'), 'src/A.java': 'class A {}\n' }),
      ...projectFiles('services/orders', {
        'pom.xml': pom(
          'orders',
          '<dependency><groupId>com.acme</groupId><artifactId>common</artifactId></dependency>',
        ),
        'src/B.java': 'class B {}\n',
      }),
    });
    writeFiles(root, { 'libs/common/src/A.java': 'class A { }\n' });

    expect((await run(root)).plan.split('\n').slice(1)).toEqual([
      '  run  libs/common (java): 1 changed file',
      '  run  services/orders (java): depends on libs/common (com.acme:common)',
    ]);
  });
});
