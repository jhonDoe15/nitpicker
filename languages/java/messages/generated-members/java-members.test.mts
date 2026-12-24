import { describe, expect, it } from 'vitest';
import { defined } from '../../builds/test-support/defined.mts';
import { javaClasses } from './java-members.mts';

const first = (source: string) => defined(javaClasses(source)[0]);

describe('javaClasses on unusual declarations', () => {
  it('keeps the array brackets of one declarator and skips one that is no name', () => {
    const { fields } = first('class A { int x, y[], 1; }');

    expect(fields.map(({ name, type }) => [name, type])).toEqual([
      ['x', 'int'],
      ['y', 'int[]'],
    ]);
  });

  it('reads the type parameters it can name', () => {
    expect(first('class A<K, @Ann V> {}').typeParameters).toEqual(['K']);
  });

  it('reads the type parameters of a header that is cut off', () => {
    expect(first('class A<T {}').typeParameters).toEqual(['T']);
  });

  it('reads no class after an annotation whose arguments are never closed', () => {
    expect(javaClasses('@Named( class A {}')).toEqual([]);
  });
});
