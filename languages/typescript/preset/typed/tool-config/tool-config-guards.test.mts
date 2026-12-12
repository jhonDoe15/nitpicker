import { describe, expect, it } from 'vitest';
import { jscpdConfigOf, knipConfigOf, tsconfigOf } from './tool-config-guards.mts';

describe('the tool config guards', () => {
  it('keep the lists of a valid config and the other settings', () => {
    expect(tsconfigOf({ include: ['src'], exclude: [], extends: './base.json' })).toEqual({
      include: ['src'],
      exclude: [],
      extends: './base.json',
    });
    expect(knipConfigOf({ entry: ['a'], project: ['b'], ignore: ['c'] })).toEqual({
      entry: ['a'],
      project: ['b'],
      ignore: ['c'],
    });
    expect(jscpdConfigOf({ path: ['src'], ignore: [], format: ['typescript'] })).toEqual({
      path: ['src'],
      ignore: [],
      format: ['typescript'],
    });
  });

  it('treat a missing jscpd format as an empty list', () => {
    expect(jscpdConfigOf({ path: ['src'], ignore: [] }).format).toEqual([]);
    expect(jscpdConfigOf({ path: ['src'], ignore: [], format: 'typescript' }).format).toEqual([]);
  });

  it.each([
    [
      'tsconfig',
      tsconfigOf,
      { include: ['src'] },
      'A tsconfig policy file needs include and exclude lists',
    ],
    [
      'knip',
      knipConfigOf,
      { entry: [], project: 1, ignore: [] },
      'A knip policy file needs entry, project and ignore lists',
    ],
    ['jscpd', jscpdConfigOf, 'text', 'A jscpd policy file needs path and ignore lists'],
  ])('reject a %s config without its lists', (_name, guard, value, message) => {
    expect(() => guard(value)).toThrow(message);
  });
});
