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

  it.each([
    [
      'a parameter property',
      'constructor(private inner: Client) {} run() { this.inner.run(); }',
      0,
    ],
    ['a declared field', 'inner: Client; run() { return this.inner.run(); }', 0],
    ['a field of an inline type', 'inner: { run(): void }; run() { this.inner.run(); }', 1],
    ['an untyped field', 'inner = make(); run() { this.inner.run(); }', 1],
    ['a missing field', 'run() { this.inner.run(); }', 1],
    ['another object', 'inner: Client; run() { other.inner.run(); }', 1],
    ['other arguments', 'inner: Client; run(a: string) { this.inner.run(); }', 1],
    ['another method', 'inner: Client; run() { this.inner.stop(); }', 1],
    ['a function', 'inner: Client; run() { run(); }', 1],
    ['nothing, but throws', 'inner: Client; run() { throw this.inner.run(); }', 1],
    ['nothing, but reads', 'inner: Client; run() { return this.inner; }', 1],
    ['nothing, being abstract', 'inner: Client; abstract run(): void;', 1],
  ])('counts the methods of a class whose method forwards to %s', (_case, body, methods) => {
    const [measured] = measuresOf(`abstract class A implements Client { ${body} }`);

    expect(measured?.methods).toBe(methods);
  });

  it('keeps no followable base for a base that is not a name', () => {
    const [mixed] = measuresOf('class A extends mix(B) {}');

    expect([mixed?.extends, mixed?.base]).toEqual(['mix(B)', undefined]);
  });
});
