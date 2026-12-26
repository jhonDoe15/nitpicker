import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../shared/test-support/temp-projects.mts';
import { PYTHON_TOP_LEVEL_EXCEPTION_RULES } from './catalog/python-config.mts';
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

describe('validate', () => {
  const exception = (rule: string) => ({
    preset: 'python',
    exceptions: [{ rule, paths: ['src/**'], reason: 'r' }],
  });

  it('allows top-level exceptions only for the rules every preset reports', () => {
    expect(() => {
      descriptor.validate(exception(PYTHON_TOP_LEVEL_EXCEPTION_RULES[0] ?? ''));
    }).not.toThrow();
    expect(() => {
      descriptor.validate(exception('react-hooks/rules-of-hooks'));
    }).toThrow('"exceptions" is not supported with "preset": "python"');
  });
});
