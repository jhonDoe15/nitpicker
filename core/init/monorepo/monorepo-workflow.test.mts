import { describe, expect, it } from 'vitest';
import { readText, useProjects } from '../test-support/projects.mts';
import { setUpMember } from './monorepo-files.mts';
import type { MemberSetup } from './monorepo-files.mts';
import { placeMonorepoWorkflow } from './monorepo-workflow.mts';

const project = useProjects();

function member(folder: string, absolute: string) {
  return { path: folder, folder, absolute, preset: 'python', declared: true };
}

describe('placeMonorepoWorkflow', () => {
  it('leaves out a project it could not set up, and names the folder under the repository', () => {
    const repository = project({
      'mono/api/pyproject.toml': '[project]\nrequires-python = ">=3.8"\n',
    });
    const root = `${repository}/mono`;
    const failed: MemberSetup = { member: member('gone', `${root}/gone`), error: 'broken' };
    const described: MemberSetup = {
      member: member('api', `${root}/api`),
      project: {
        preset: 'python',
        summary: 'Python',
        notes: [],
        family: 'python',
        testRunner: 'pytest',
        typeChecker: 'mypy',
      },
    };

    const placed = placeMonorepoWorkflow([failed, described], {
      root,
      repository,
      version: '1.2.3',
    });

    expect(placed.notes).toEqual([
      'pyproject.toml allows Python 3.8 (">=3.8"), and the python-rules, mutmut and dependency checks need Python 3.10 or newer, so the CI job runs Python 3.10.',
    ]);
    const workflow = readText(repository, placed.relative);
    expect(workflow.split('\n').filter((line) => line.includes('working-directory'))).toEqual([
      '        working-directory: "mono"',
      '        working-directory: mono/api',
      '        working-directory: mono/api',
      '          working-directory: mono',
    ]);
  });
});

describe('setUpMember', () => {
  it('records why a project could not be described', () => {
    const root = project({ 'empty/README.md': 'nothing\n' });

    expect(setUpMember(member('empty', `${root}/empty`), '24.0.0')).toEqual({
      member: member('empty', `${root}/empty`),
      error: `Nothing to detect in ${root}/empty: no package.json, pom.xml, build.gradle, pyproject.toml or other project file. Run nitpicker init in the project's directory.`,
    });
  });
});
