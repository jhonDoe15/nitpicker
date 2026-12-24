import { describe, expect, it } from 'vitest';
import { selectProjects } from './select-projects.mts';
import type { SelectionQuery, Selected } from './select-projects.mts';
import type { PlanProject } from '../project-types.mts';
import { isToolchainFileFor } from './toolchain-files.mts';

function select(
  query: Partial<SelectionQuery> & Pick<SelectionQuery, 'projects' | 'changed' | 'graph'>,
): Selected {
  return selectProjects({ all: false, ...query });
}

function project(
  path: string,
  preset = 'typescript',
  sharedFiles: readonly string[] = [],
  prefix = '.',
): PlanProject {
  return {
    path,
    folder: path,
    absolute: path,
    overlay: undefined,
    repoPath: prefix === '.' ? path : `${prefix}/${path}`,
    preset,
    sharedFiles,
  };
}

const PROJECTS = [
  project('web'),
  project('services/api', 'python'),
  project('services/app', 'java'),
  project('libs/core'),
];

const GRAPH = new Map<string, Set<string>>([
  ['web', new Set(['libs/core'])],
  ['services/api', new Set<string>()],
  ['services/app', new Set<string>()],
  ['libs/core', new Set<string>()],
]);

function choose(changed: string[], extra: Partial<SelectionQuery> = {}) {
  const { selection, outside } = select({
    projects: PROJECTS,
    changed,
    graph: GRAPH,
    ...extra,
  });
  return {
    outside,
    selected: Object.fromEntries(
      selection.map(({ path, selected, reason }) => [path, selected ? reason : undefined]),
    ),
  };
}

describe('projects with changed files', () => {
  it('selects the project holding a changed file and skips the rest', () => {
    expect(choose(['web/src/a.ts', 'web/src/b.ts']).selected).toEqual({
      web: '2 changed files',
      'services/api': undefined,
      'services/app': undefined,
      'libs/core': undefined,
    });
  });

  it('gives a file to the deepest project that contains it', () => {
    const projects = [project('.'), project('api')];
    const { selection } = select({
      projects,
      changed: ['api/x.py', 'README.md'],
      graph: new Map<string, Set<string>>(),
    });

    expect(selection.map(({ path, reason }) => [path, reason])).toEqual([
      ['.', '1 changed file'],
      ['api', '1 changed file'],
    ]);
  });

  it('selects nothing when nothing changed', () => {
    expect(Object.values(choose([]).selected)).toEqual([
      undefined,
      undefined,
      undefined,
      undefined,
    ]);
  });
});

describe('projects that depend on a changed one', () => {
  it('are selected with the project they depend on named', () => {
    expect(choose(['libs/core/src/a.ts']).selected).toEqual({
      'libs/core': '1 changed file',
      web: 'depends on libs/core',
      'services/api': undefined,
      'services/app': undefined,
    });
  });
});

describe('files outside every project', () => {
  it('select the projects of the toolchain they belong to', () => {
    expect(choose(['pnpm-lock.yaml']).selected).toEqual({
      web: 'pnpm-lock.yaml changed',
      'libs/core': 'pnpm-lock.yaml changed',
      'services/api': undefined,
      'services/app': undefined,
    });
    expect(choose(['uv.lock']).selected['services/api']).toBe('uv.lock changed');
    expect(choose(['gradle/wrapper/gradle-wrapper.properties']).selected['services/app']).toBe(
      'gradle/wrapper/gradle-wrapper.properties changed',
    );
  });

  it('are listed when nothing uses them', () => {
    const { outside, selected } = choose(['README.md', 'docs/guide.md']);

    expect(outside).toEqual(['README.md', 'docs/guide.md']);
    expect(Object.values(selected)).toEqual([undefined, undefined, undefined, undefined]);
  });

  it('are not listed when they sit beside the monorepo in a larger repository', () => {
    const { outside } = choose(['other/readme.md', 'mono/README.md'], { prefix: 'mono' });

    expect(outside).toEqual(['mono/README.md']);
  });
});

describe('a shared config file', () => {
  it('selects the projects that extend it, wherever it lives', () => {
    const projects = [
      project('web', 'typescript', ['base.json']),
      project('api', 'python', ['base.json', 'team/py.json']),
      project('app', 'java'),
    ];
    const { selection, outside } = select({
      projects,
      changed: ['team/py.json', 'base.json'],
      graph: new Map<string, Set<string>>(),
    });

    expect(selection.map(({ path, reason }) => [path, reason])).toEqual([
      ['web', 'shared config base.json changed'],
      ['api', 'shared config team/py.json changed'],
      ['app', 'no changed files'],
    ]);
    expect(outside).toEqual([]);
  });

  it('prefers the project own changes in the reason', () => {
    const { selection } = select({
      projects: [project('web', 'typescript', ['base.json'])],
      changed: ['base.json', 'web/a.ts'],
      graph: new Map<string, Set<string>>(),
    });

    expect(selection[0]?.reason).toBe('1 changed file');
  });
});

describe('the root config and broken configs', () => {
  it('select every project when the root config changes', () => {
    const { selected } = choose(['nitpicker.config.json'], {
      rootConfigFiles: ['nitpicker.config.json', 'shared/base.json'],
    });

    expect(Object.values(selected)).toEqual(
      Array(4).fill('root config nitpicker.config.json changed'),
    );
  });

  it('select a project whose config has an error, changed or not', () => {
    const { selection } = select({
      projects: [{ ...project('web'), configError: 'bad' }, project('libs/core')],
      changed: [],
      graph: new Map<string, Set<string>>(),
    });

    expect(selection.map(({ path, selected, reason }) => [path, selected, reason])).toEqual([
      ['web', true, 'its config has an error'],
      ['libs/core', false, 'no changed files'],
    ]);
  });
});

describe('--project and --all', () => {
  it('--project runs the named projects whether or not they changed, and nothing else', () => {
    const { selected } = choose(['web/a.ts'], { requested: ['services/api'] });

    expect(selected).toEqual({
      web: undefined,
      'services/api': 'requested with --project',
      'services/app': undefined,
      'libs/core': undefined,
    });
  });

  it('--project refuses a name that is not a project and lists the projects', () => {
    expect(() => choose([], { requested: ['nope', 'web'] })).toThrow(
      '--project names nope, which is not a project of this repository. ' +
        'Projects: web, services/api, services/app, libs/core',
    );
  });

  it('--all selects every project', () => {
    expect(Object.values(choose([], { all: true }).selected)).toEqual([
      '--all',
      '--all',
      '--all',
      '--all',
    ]);
  });

  it('--all with --project keeps to the named projects', () => {
    expect(choose([], { all: true, requested: ['web'] }).selected['web']).toBe(
      'requested with --project',
    );
    expect(choose([], { all: true, requested: ['web'] }).selected['libs/core']).toBeUndefined();
  });
});

describe('toolchain files', () => {
  it.each([
    ['typescript', 'package.json', true],
    ['javascript', 'config/tsconfig.base.json', true],
    ['typescript', 'tools/package.json', false],
    ['typescript', 'tools/yarn.lock', false],
    ['python', 'scripts/pyproject.toml', false],
    ['java', 'samples/pom.xml', false],
    ['typescript', 'bun.lock', true],
    ['typescript', 'uv.lock', false],
    ['python', 'requirements-dev.txt', true],
    ['python', 'pyproject.toml', true],
    ['python', 'package.json', false],
    ['java', 'settings.gradle.kts', true],
    ['kotlin', 'gradle/libs.versions.toml', true],
    ['java', 'buildSrc/src/Plugin.kt', true],
    ['java', 'pom.xml', true],
    ['java', 'README.md', false],
    ['rust', 'Cargo.lock', true],
    ['rust', '.cargo/config.toml', true],
    ['rust', 'crates/a/Cargo.toml', false],
    ['rust', 'package.json', false],
    [undefined, 'yarn.lock', true],
  ])('%s: %s -> %s', (preset, file, expected) => {
    expect(isToolchainFileFor(preset, file)).toBe(expected);
  });

  it('are read from the top of a monorepo that sits in a folder of the repository', () => {
    expect(
      ['apps/package.json', 'package.json', 'apps/tools/package.json'].map((file) =>
        isToolchainFileFor('typescript', file, 'apps'),
      ),
    ).toEqual([true, false, false]);
  });
});

describe('one folder gated by two presets', () => {
  const shared = [project('.@java', 'java'), project('.@typescript')].map((entry) => ({
    ...entry,
    repoPath: '.',
  }));

  function sharedChoice(changed: string[]): string[] {
    const { selection } = select({
      projects: shared,
      changed,
      graph: new Map<string, Set<string>>(),
    });
    return selection.filter(({ selected }) => selected).map(({ path }) => path);
  }

  it('gives each file to the preset that checks its language or toolchain', () => {
    expect(sharedChoice(['src/main/java/A.java'])).toEqual(['.@java']);
    expect(sharedChoice(['src/main/webapp/a.ts'])).toEqual(['.@typescript']);
    expect(sharedChoice(['package.json'])).toEqual(['.@typescript']);
    expect(sharedChoice(['pom.xml'])).toEqual(['.@java']);
    expect(sharedChoice(['README.md'])).toEqual(['.@java']);
  });
});

describe('toolchain files of a project without a preset', () => {
  it('are the TypeScript ones', () => {
    expect([
      isToolchainFileFor(undefined, 'package.json'),
      isToolchainFileFor('unknown', 'pyproject.toml'),
    ]).toEqual([true, false]);
  });
});
