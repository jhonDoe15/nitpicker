import ts from 'typescript';
import { describe, expect, it } from 'vitest';
import { measureClasses } from './class-measures.mts';

const measuresOf = (text: string) =>
  measureClasses(ts.createSourceFile('a.ts', text, ts.ScriptTarget.Latest, true), ['a.ts', 'a.ts']);

describe('class measures', () => {
  it.each(['public', 'protected', 'private', 'readonly', 'override'])(
    'counts a %s constructor parameter as a field',
    (modifier) => {
      const [measured] = measuresOf(`class A { constructor(${modifier} a: string) {} }`);

      expect(measured?.fields).toBe(1);
    },
  );

  it('names a class by itself or its variable, and leaves the rest anonymous', () => {
    const measured = measuresOf(
      'const Held = class {};\nregister(class {});\nconst { a } = class {};\n',
    );

    expect(measured.map(({ name, local }) => [name, local])).toEqual([
      ['Held', 'Held'],
      ['<anonymous>', undefined],
      ['<anonymous>', undefined],
    ]);
  });

  it('keeps no followable base for a base that is not a name', () => {
    const [mixed] = measuresOf('class A extends mix(B) {}');

    expect([mixed?.extends, mixed?.base]).toEqual(['mix(B)', undefined]);
  });
});
