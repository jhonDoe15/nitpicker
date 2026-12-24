import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../shared/test-support/temp-projects.mts';
import { describePythonProject } from './describe-project.mts';

const projectWith = useTempProjects('nitpicker-python-describe-');

describe('describePythonProject', () => {
  it.each([
    ['a bare project', {}, 'pip', 'mypy'],
    ['a PDM lockfile', { 'pdm.lock': '' }, 'pdm', 'mypy'],
    ['a [tool.uv] table', { 'pyproject.toml': '[tool.uv]\n' }, 'uv', 'mypy'],
    ['a [tool.poetry] table', { 'pyproject.toml': '[tool.poetry]\n' }, 'poetry', 'mypy'],
    ['a uv lockfile', { 'uv.lock': '' }, 'uv', 'mypy'],
    ['a pyright config', { 'pyrightconfig.json': '{}' }, 'pip', 'pyright'],
  ])('describes %s', (_case, files, tool, typeChecker) => {
    expect(describePythonProject(projectWith(files))).toEqual({
      preset: 'python',
      family: 'python',
      tool,
      testRunner: 'unittest',
      typeChecker,
      notes: [],
      summary: `Python, ${tool}, unittest, ${typeChecker}, ruff`,
    });
  });
});
