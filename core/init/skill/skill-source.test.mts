import { mkdirSync, symlinkSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { textOf } from '../../../shared/values/readers.mts';
import { packageVersion } from '../../help/package-version.mts';
import type { FileMap } from '../../diff/git/test-support/fixture-files.mts';
import { init, useProjects } from '../test-support/projects.mts';
import { skillSource } from './skill-source.mts';
import { loadAllLanguages } from '../../languages/language-table.mts';

await loadAllLanguages();

const createProject = useProjects();
const INSTALLED = { 'node_modules/nitpicker/package.json': '{"version":"0.0.1"}' };
const PYTHON = { 'pyproject.toml': '[project]\nname = "app"\n', 'app/main.py': 'VALUE = 1\n' };

function skillSection(output: string) {
  const sections = output.split('\n\n');
  return sections.find((section) => section.startsWith('Install the agent skill:'));
}

function project(files: FileMap) {
  return createProject(files, { repository: true });
}

describe('the source init prints for the agent skill', () => {
  it('is the installed package when the project has nitpicker in node_modules', () => {
    const root = project({ 'package.json': '{}', ...INSTALLED });

    expect(skillSource(root, { repository: root, version: '9.9.9' })).toBe(
      './node_modules/nitpicker',
    );
  });

  it('is the release when the project lies outside the repository', () => {
    const root = project({ 'package.json': '{}' });

    expect(skillSource(root, { repository: `${root}/elsewhere`, version: '9.9.9' })).toBe(
      'jhonDoe15/nitpicker#v9.9.9',
    );
  });

  it('is the hoisted package of a workspace, relative to the project', () => {
    const root = project({ 'packages/app/package.json': '{}', ...INSTALLED });
    const app = path.join(root, 'packages', 'app');

    expect(skillSource(app, { repository: root, version: '9.9.9' })).toBe(
      '../../node_modules/nitpicker',
    );
  });

  it('follows a linked package, as pnpm installs it', () => {
    const root = project({ 'package.json': '{}', 'store/nitpicker/package.json': '{}' });
    mkdirSync(path.join(root, 'node_modules'));
    symlinkSync(
      path.join(root, 'store', 'nitpicker'),
      path.join(root, 'node_modules', 'nitpicker'),
    );

    expect(skillSource(root, { repository: root, version: '9.9.9' })).toBe(
      './node_modules/nitpicker',
    );
  });

  it('ignores a package installed above the repository', () => {
    const outer = createProject({ ...INSTALLED, 'repository/package.json': '{}' });
    const root = path.join(outer, 'repository');

    expect(skillSource(root, { repository: root, version: '1.2.3-rc.1' })).toBe(
      'jhonDoe15/nitpicker#v1.2.3-rc.1',
    );
  });

  it('is the release tag of the running version in a project without node_modules', async () => {
    const root = project(PYTHON);

    expect(skillSection((await init(root)).stdoutText)).toBe(
      `Install the agent skill:\n  npx skills add jhonDoe15/nitpicker#v${textOf(packageVersion())} --skill nitpicker-python`,
    );
  });

  it('is printed by init for an installed package', async () => {
    const root = project({
      'package.json': '{}',
      'src/index.ts': 'export const value = 1;\n',
      ...INSTALLED,
    });

    expect(skillSection((await init(root)).stdoutText)).toBe(
      'Install the agent skill:\n  npx skills add ./node_modules/nitpicker --skill nitpicker-typescript',
    );
  });
});
