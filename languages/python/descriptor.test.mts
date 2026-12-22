import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../shared/test-support/temp-projects.mts';
import { descriptor } from './descriptor.mts';

const projectWith = useTempProjects('nitpicker-python-descriptor-');

describe('layoutRoots', () => {
  it('detects the source roots of a project that carries a Python marker', () => {
    const root = projectWith({ 'pyproject.toml': '', 'src/demo/__init__.py': '' });

    expect(descriptor.layoutRoots({ headProjectRoot: root })).toEqual(['src']);
  });

  it('reports no roots for a project without a Python marker', () => {
    const root = projectWith({ 'src/demo/__init__.py': '' });

    expect(descriptor.layoutRoots({ headProjectRoot: root })).toEqual([]);
  });
});
