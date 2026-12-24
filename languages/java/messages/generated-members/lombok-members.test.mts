import { describe, expect, it } from 'vitest';
import { defined } from '../../builds/test-support/defined.mts';
import { javaClasses } from './java-members.mts';
import { equalsWithoutSuper } from './lombok-members.mts';

const context = { raw: '', imported: new Set<string>(), config: () => undefined };

describe('equalsWithoutSuper', () => {
  it.each([
    ['a class that extends nothing', 'class A {}'],
    ['a record', 'record A() {}'],
  ])('is false for %s', (_case, source) => {
    expect(equalsWithoutSuper(defined(javaClasses(source)[0]), context)).toBe(false);
  });
});
