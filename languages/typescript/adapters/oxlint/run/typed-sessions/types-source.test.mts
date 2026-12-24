import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../../shared/test-support/temp-projects.mts';
import { nativeCompilerPath } from '../../../typed-engine/compiler-binary.mts';
import { typesSource } from './types-source.mts';

const projectWith = useTempProjects('nitpicker-types-source-');
const environment = {};

describe.skipIf(nativeCompilerPath() === undefined)('the source of the typed rules', () => {
  it('is the tsconfig the run names', () => {
    const projectRoot = projectWith({ 'tsconfig.json': '{}', 'tsconfig.lint.json': '{}' });
    const projectConfigPath = path.join(projectRoot, 'tsconfig.lint.json');

    expect(typesSource({ projectRoot, projectConfigPath, environment })?.project).toBe(
      projectConfigPath,
    );
  });

  it('is the tsconfig of the project when the run names none', () => {
    const projectRoot = projectWith({ 'tsconfig.json': '{}' });

    expect(typesSource({ projectRoot, projectConfigPath: undefined, environment })?.project).toBe(
      path.join(projectRoot, 'tsconfig.json'),
    );
  });

  it('is missing in a project without a tsconfig', () => {
    const projectRoot = projectWith({ 'a.ts': '' });

    expect(typesSource({ projectRoot, projectConfigPath: undefined, environment })).toBeUndefined();
  });
});
