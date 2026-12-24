import { readSnippet } from '../files/agents-md.mts';
import { existsSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { fieldOf } from '../../../shared/values/readers.mts';
import { packageVersion } from '../../help/package-version.mts';
import { inspectRepository } from '../../projects/plan/inspect.mts';
import * as expected from '../test-support/monorepo-expected.mts';
import { init, readText, useProjects } from '../test-support/projects.mts';
import { loadAllLanguages, DEFAULT_PRESET } from '../../languages/language-table.mts';

await loadAllLanguages();

const createProject = useProjects();
const WORKFLOW = '.github/workflows/nitpicker.yml';

function normalized(text: string): string {
  return text
    .replaceAll(packageVersion(), '<version>')
    .replace(/(uses: actions\/[\w-]+)@v[\d.]+/gu, '$1@<pin>');
}

function lines(expectedLines: readonly string[]): string {
  return expectedLines.join('\n');
}

const POLYGLOT = {
  'web/package.json': '{"name":"web"}\n',
  'web/src/index.ts': 'export const value = 1;\n',
  'api/pyproject.toml': '[project]\nname = "api"\nversion = "0.1.0"\n',
  'api/src/api/app.py': 'VALUE = 1\n',
  'service/settings.gradle': "rootProject.name = 'service'\n",
  'service/build.gradle': "plugins { id 'java' }\n",
  'service/src/main/java/App.java': 'class App {}\n',
};

function presetsOf(root: string) {
  const { plan } = inspectRepository({ root });
  if (plan === undefined) {
    throw new TypeError('inspectRepository found no plan');
  }
  return plan.projects.map(({ path: folder, preset, configError }) => ({
    folder,
    preset,
    configError,
  }));
}

describe('init at the top of a repository with several projects', () => {
  it('lists the projects in the top config and writes one workflow for every toolchain', async () => {
    const root = createProject(POLYGLOT, { repository: true });

    const result = await init(root, '--ci', 'github');

    expect(result.exitCode).toBe(0);
    expect(JSON.parse(readText(root, 'nitpicker.config.json'))).toEqual({
      projects: [
        { path: 'api', preset: 'python' },
        { path: 'service', preset: 'java' },
        { path: 'web', preset: DEFAULT_PRESET },
      ],
    });
    expect(
      ['web', 'api', 'service'].map((folder) =>
        existsSync(path.join(root, folder, 'nitpicker.config.json')),
      ),
    ).toEqual([false, false, false]);
    expect(presetsOf(root)).toEqual([
      { folder: 'api', preset: 'python', configError: undefined },
      { folder: 'service', preset: 'java', configError: undefined },
      { folder: 'web', preset: DEFAULT_PRESET, configError: undefined },
    ]);
    expect(normalized(readText(root, WORKFLOW))).toBe(lines(expected.POLYGLOT_WORKFLOW));
    expect(normalized(result.stdoutText)).toBe(lines(expected.POLYGLOT_OUTPUT));
  });
  it('adds the agent guidance when asked', async () => {
    const root = createProject(POLYGLOT, { repository: true });

    await init(root, '--agents-md');

    expect(readText(root, 'AGENTS.md')).toBe(`${readSnippet()}\n`);
  });
  it('leaves every file it wrote as it is on a second run', async () => {
    const root = createProject(POLYGLOT, { repository: true });
    await init(root, '--ci', 'github');

    const again = await init(root, '--ci', 'github');

    expect(again.exitCode).toBe(0);
    expect(normalized(again.stdoutText)).toBe(lines(expected.REPEATED_OUTPUT));
  });
  it('shows the projects list as a diff and keeps a top config that lists none', async () => {
    const root = createProject(
      { ...POLYGLOT, 'nitpicker.config.json': '{ "exclude": ["docs/**"] }\n' },
      { repository: true },
    );

    const result = await init(root);

    expect(result.exitCode).toBe(1);
    expect(readText(root, 'nitpicker.config.json')).toBe('{ "exclude": ["docs/**"] }\n');
    expect(normalized(result.stdoutText)).toBe(lines(expected.KEPT_TOP_CONFIG_OUTPUT));
  });
  it('declares the preset only for a workspace package the run would get wrong', async () => {
    const root = createProject(
      {
        'package.json': '{"name":"root","private":true,"workspaces":["packages/*"]}\n',
        'package-lock.json': '{"lockfileVersion":3}\n',
        'packages/a/package.json': '{"name":"a"}\n',
        'packages/a/src/index.ts': 'export const a = 1;\n',
        'packages/b/package.json': '{"name":"b"}\n',
        'packages/b/src/index.js': 'export const b = 1;\n',
      },
      { repository: true },
    );

    const result = await init(root, '--ci', 'github');

    expect(result.exitCode).toBe(0);
    expect(existsSync(path.join(root, 'nitpicker.config.json'))).toBe(false);
    expect(existsSync(path.join(root, 'packages/a/nitpicker.config.json'))).toBe(false);
    expect(JSON.parse(readText(root, 'packages/b/nitpicker.config.json'))).toEqual({
      preset: 'javascript',
    });
    expect(normalized(readText(root, WORKFLOW))).toBe(lines(expected.WORKSPACE_WORKFLOW));
    expect(normalized(result.stdoutText)).toBe(lines(expected.WORKSPACE_OUTPUT));
  });
  it('keeps a member config that declares another preset and shows the diff', async () => {
    const root = createProject(
      {
        'package.json': '{"name":"root","private":true,"workspaces":["packages/*"]}\n',
        'packages/b/package.json': '{"name":"b"}\n',
        'packages/b/src/index.js': 'export const b = 1;\n',
        'packages/c/package.json': '{"name":"c"}\n',
        'packages/c/src/index.ts': 'export const c = 1;\n',
      },
      { repository: true },
    );
    writeFileSync(path.join(root, 'packages/b/nitpicker.config.json'), '{ "exclude": [] }\n');

    const result = await init(root);

    expect(result.exitCode).toBe(1);
    expect(readText(root, 'packages/b/nitpicker.config.json')).toBe('{ "exclude": [] }\n');
    expect(normalized(result.stdoutText)).toBe(lines(expected.KEPT_MEMBER_CONFIG_OUTPUT));
  });
  it('writes the source roots of a member whose code is not under src', async () => {
    const root = createProject(
      {
        'package.json': '{"name":"root","private":true,"workspaces":["examples/*"]}\n',
        'examples/app/package.json': '{"name":"app"}\n',
        'examples/app/components/App.tsx': 'export const app = 1;\n',
        'examples/top/package.json': '{"name":"top"}\n',
        'examples/top/server.mjs': 'export const top = 1;\n',
      },
      { repository: true },
    );

    const result = await init(root);

    expect(JSON.parse(readText(root, 'examples/app/nitpicker.config.json'))).toEqual({
      preset: DEFAULT_PRESET,
      layout: { sourceRoots: ['components'] },
    });
    expect(JSON.parse(readText(root, 'examples/top/nitpicker.config.json'))).toEqual({
      preset: 'javascript',
      layout: { sourceRoots: ['.'] },
    });
    expect(result.stdoutText).not.toContain('No config of its own needed');
  });
  it('gives the frontend of a Java application its own entry beside the java preset', async () => {
    const root = createProject(
      {
        'pom.xml': '<project><artifactId>shop</artifactId></project>\n',
        'src/main/java/shop/App.java': 'package shop;\nclass App {}\n',
        'package.json': '{"name":"shop"}\n',
        'src/main/webapp/app/index.tsx': 'export const app = 1;\n',
      },
      { repository: true },
    );

    const result = await init(root);
    const again = await init(root);

    expect(JSON.parse(readText(root, 'nitpicker.config.json'))).toEqual({
      projects: [
        { path: '.', preset: 'java' },
        { path: '.', preset: DEFAULT_PRESET },
      ],
    });
    expect(presetsOf(root).map(({ preset }) => preset)).toEqual(['java', DEFAULT_PRESET]);
    expect([result.exitCode, again.exitCode]).toEqual([0, 0]);
    expect(result.stdoutText.split('\n').filter((line) => line.startsWith('.@'))).toEqual([
      '.@java: Java, Maven (preset "java")',
      '.@typescript: TypeScript, npm, Vitest (preset "typescript")',
    ]);
  });
  it('lists the folder once when the Maven build holds no Java code', async () => {
    const root = createProject(
      {
        'pom.xml': '<project><artifactId>web</artifactId></project>\n',
        'package.json': '{"name":"web"}\n',
        'src/main/webapp/app/index.tsx': 'export const app = 1;\n',
      },
      { repository: true },
    );

    await init(root);

    const config: unknown = JSON.parse(readText(root, 'nitpicker.config.json'));
    expect(fieldOf(config, 'projects')).toBeUndefined();
  });
});
