import { existsSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../diff/git/test-support/fixture-files.mts';
import {
  projectFiles,
  useMonorepoFixtures,
  violation,
  type MonorepoRun,
} from '../test-support/monorepo-harness.mts';

const { repository, run } = useMonorepoFixtures();

function manifest(name: string, dependencies: object = {}): string {
  return JSON.stringify({ name, version: '1.0.0', dependencies });
}

function workspaceRepository(extra: Record<string, string> = {}): string {
  return repository({
    'package.json': JSON.stringify({ name: 'root', workspaces: ['packages/*'] }),
    ...projectFiles('packages/core', {
      'package.json': manifest('core'),
      'src/a.ts': 'export {};\n',
    }),
    ...projectFiles('packages/ui', {
      'package.json': manifest('ui', { core: 'workspace:*' }),
      'src/a.ts': 'export {};\n',
    }),
    ...projectFiles('packages/docs', {
      'package.json': manifest('docs'),
      'src/a.ts': 'export {};\n',
    }),
    ...extra,
  });
}

function statuses(result: MonorepoRun) {
  return Object.fromEntries(
    result.json('summary.json').projects.map(({ path: project, status }) => [project, status]),
  );
}

describe('projects found without a "projects" setting', () => {
  it('are detected from the workspaces and say so', async () => {
    const root = workspaceRepository();
    writeFiles(root, { 'packages/docs/src/a.ts': violation('d') });

    const result = await run(root);

    expect(result.plan.split('\n')).toEqual([
      'Monorepo: 3 projects detected (package.json workspaces). ' +
        'List them in "projects" of nitpicker.config.json to choose them; ' +
        '"projects": [] keeps this repository one project.',
      '  run  packages/docs (typescript): 1 changed file',
      '  skip 2 projects: no changed files (--details lists them)',
    ]);
    expect(result.exitCode).toBe(1);
    expect(result.json('summary.json').source).toBe('detected');
  });

  it('keep one project when the list is empty', async () => {
    const root = workspaceRepository({
      'nitpicker.config.json': '{"projects":[]}',
      ...projectFiles('.', { 'src/index.ts': 'export const root = 1;\n' }),
    });
    writeFiles(root, { 'packages/docs/src/a.ts': 'export const changed = 1;\n' });

    const result = await run(root);

    expect(result.out).not.toContain('Monorepo');
    expect(result.exitCode).toBe(0);
  });
});

describe('projects that depend on a changed one', () => {
  it('run after it changes, and the ones nothing depends on are skipped', async () => {
    const root = workspaceRepository();
    writeFiles(root, { 'packages/core/src/a.ts': violation('c') });

    const result = await run(root);

    expect(statuses(result)).toEqual({
      'packages/core': 'failed',
      'packages/docs': 'skipped',
      'packages/ui': 'passed',
    });
    expect(result.plan.split('\n').slice(1)).toEqual([
      '  run  packages/core (typescript): 1 changed file',
      '  run  packages/ui (typescript): depends on packages/core',
      '  skip 1 project: no changed files (--details lists them)',
    ]);
  });

  it('do not pull in the project they depend on', async () => {
    const root = workspaceRepository();
    writeFiles(root, { 'packages/ui/src/a.ts': 'export const ui = 1;\n' });

    expect(statuses(await run(root))).toEqual({
      'packages/core': 'skipped',
      'packages/docs': 'skipped',
      'packages/ui': 'passed',
    });
  });
});

describe('files outside every project', () => {
  it('run the projects of a toolchain when its lockfile changes', async () => {
    const root = workspaceRepository({ 'package-lock.json': '{}\n' });
    writeFiles(root, { 'package-lock.json': '{"lockfileVersion":3}\n', 'README.md': 'hi\n' });

    const result = await run(root);

    expect(Object.values(statuses(result))).toEqual(['passed', 'passed', 'passed']);
    expect(result.json('summary.json').outsideProjects).toEqual(['README.md']);
    expect(result.plan.split('\n').slice(1)).toEqual([
      '  run  packages/core (typescript): package-lock.json changed',
      '  run  packages/docs (typescript): package-lock.json changed',
      '  run  packages/ui (typescript): package-lock.json changed',
      'Changed files outside every project, not checked: README.md',
    ]);
  });
});

describe('a project at the repository root', () => {
  it('has its report folder apart from the combined files', async () => {
    const root = repository({
      'nitpicker.config.json': JSON.stringify({ projects: ['.', 'api'] }),
      ...projectFiles('.', { 'package.json': manifest('root'), 'src/a.ts': 'export {};\n' }),
      ...projectFiles('api', { 'package.json': manifest('api'), 'src/a.ts': 'export {};\n' }),
    });
    writeFiles(root, { 'src/a.ts': violation('r') });

    const result = await run(root);

    expect(result.exitCode).toBe(1);
    expect(statuses(result)).toEqual({ '.': 'failed', api: 'skipped' });
    expect(result.json('_root/new-findings.json')).toHaveLength(1);
    expect(result.json('summary.json').projects[0]?.report).toBe('_root');
  });
});

describe('--project, --all and --defer-exit', () => {
  it('--project runs the named projects even without changes', async () => {
    const result = await run(workspaceRepository(), ['--project', './packages/docs/']);

    expect(statuses(result)).toEqual({
      'packages/core': 'skipped',
      'packages/docs': 'passed',
      'packages/ui': 'skipped',
    });
    expect(result.plan.split('\n').slice(1)).toEqual([
      '  run  packages/docs (typescript): requested with --project',
      '  skip 2 projects: not requested (--details lists them)',
    ]);
  });

  it('--all runs every project against the whole checkout', async () => {
    const root = workspaceRepository();
    writeFiles(root, { 'packages/ui/src/a.ts': violation('u') });

    const result = await run(root, ['--all'], { withoutBase: true });

    expect(result.exitCode).toBe(1);
    expect(statuses(result)).toEqual({
      'packages/core': 'passed',
      'packages/docs': 'passed',
      'packages/ui': 'failed',
    });
    expect(result.json('packages/ui/findings.json')).toHaveLength(1);
    expect(result.json('summary.json').newEnforceableFindings).toBe(1);
  });

  it('--defer-exit reports failures but exits zero', async () => {
    const root = workspaceRepository();
    writeFiles(root, { 'packages/core/src/a.ts': violation('c') });

    const result = await run(root, ['--defer-exit']);

    expect(result.exitCode).toBe(0);
    expect(result.json('summary.json').counts.failed).toBe(1);
  });

  it('--project outside a monorepo says what to do', async () => {
    const root = repository({
      'package.json': manifest('solo'),
      ...projectFiles('.', { 'src/a.ts': 'export {};\n' }),
    });

    const result = await run(root, ['--project', 'web']);

    expect(result.exitCode).toBe(2);
    expect(result.err).toBe(
      'nitpicker failed: --project needs a repository with several projects. ' +
        'List them in "projects" of nitpicker.config.json, or drop --project to check this one project.\n',
    );
  });
});

describe('reports of an earlier run', () => {
  it('are removed for a project that is skipped this time', async () => {
    const root = workspaceRepository();
    writeFiles(root, { 'packages/core/src/a.ts': violation('c') });
    const first = await run(root);
    const staleSummary = path.join(first.reports, 'packages/ui/summary.json');
    expect(existsSync(staleSummary)).toBe(true);
    writeFiles(root, { 'packages/core/src/a.ts': 'export {};\n' });

    const second = await run(root, ['--output', first.reports]);

    expect(second.exitCode).toBe(0);
    expect(existsSync(staleSummary)).toBe(false);
  });
});

describe('commands that work on one project', () => {
  it('refuse to run at the top of a monorepo', async () => {
    const root = workspaceRepository();

    const cache = await run(root, [], { command: ['cache', 'publish'] });
    const aggregate = await run(root, [], { command: ['aggregate'] });

    const expected = (command: string): string =>
      `nitpicker: "${command}" works on one project, and <root> is a monorepo of 3 projects ` +
      '(packages/core, packages/docs, packages/ui). Run it in a project folder ' +
      `(cd packages/core && nitpicker ${command} ...), or set "projects": [] in the root ` +
      'nitpicker.config.json to gate the repository as one project.\n';
    expect([cache.exitCode, cache.err.replaceAll(root, '<root>')]).toEqual([2, expected('cache')]);
    expect([aggregate.exitCode, aggregate.err.replaceAll(root, '<root>')]).toEqual([
      2,
      expected('aggregate'),
    ]);
  });
});
