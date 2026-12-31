import { describe, expect, it } from 'vitest';
import { runtimeTargets } from './runtime-targets.mts';

describe('runtime entries of a linked workspace package', () => {
  it.each([
    [{ main: 'dist/index.js' }, '', ['dist/index.js', 'index.js']],
    [{ exports: null, main: 'dist/index.js' }, '', ['dist/index.js', 'index.js']],
    [{ exports: './dist/index.js' }, '', ['./dist/index.js']],
    [{ exports: ['./dist/index.js'] }, '', ['./dist/index.js']],
    [{ exports: { import: './dist/index.js' } }, '', ['./dist/index.js']],
    [{ exports: { '.': './dist/index.js' } }, '', ['./dist/index.js']],
    [{ exports: { './tool': './dist/tool.js' } }, 'tool', ['./dist/tool.js']],
    [
      { exports: { types: './dist/index.d.ts', import: './dist/index.js' } },
      '',
      ['./dist/index.js'],
    ],
    [{}, 'tool', ['tool']],
  ])('reads the exported entry of %j for %s', (fields, subpath, targets) => {
    expect(runtimeTargets(fields, subpath)).toEqual(targets);
  });

  it.each([
    [{ exports: { './tool': './dist/tool.js' }, main: 'dist/index.js' }, ''],
    [{ exports: { '.': null }, main: 'dist/index.js' }, ''],
    [{ exports: { './tool': null } }, 'tool'],
    [{ exports: './dist/index.js' }, 'tool'],
    [{ exports: { import: './dist/index.js' } }, 'tool'],
    [{ exports: 'elsewhere/index.js' }, ''],
    [{ exports: { types: './dist/index.d.ts' } }, ''],
    [{ exports: { '.': { types: './dist/index.d.ts', import: null } } }, ''],
    [{ exports: { 'types@>=5': './dist/index.d.ts' } }, ''],
    [{ exports: './dist/index.d.ts' }, ''],
  ])('does not bypass an export restriction in %j for %s', (fields, subpath) => {
    expect(runtimeTargets(fields, subpath)).toEqual([]);
  });

  it('does not use a declaration field as a runtime entry', () => {
    expect(runtimeTargets({ types: 'dist/index.d.ts', typings: 'dist/index.d.ts' }, '')).toEqual([
      'index.js',
    ]);
  });

  it.each(['main', 'module', 'source'])(
    'does not use a declaration named by %s as a runtime entry',
    (field) => {
      expect(runtimeTargets({ [field]: 'dist/index.d.ts' }, '')).toEqual(['index.js']);
    },
  );
});
