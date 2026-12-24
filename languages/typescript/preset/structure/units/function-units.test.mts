import ts from 'typescript';
import { describe, expect, it } from 'vitest';
import { functionUnits } from './function-units.mts';

const unitsOf = (source: string) =>
  functionUnits(ts.createSourceFile('a.ts', source, ts.ScriptTarget.Latest, true)).units.map(
    ({ kind, name, start }) => `${kind} ${String(start)} ${name}`,
  );

describe('functionUnits', () => {
  it('qualifies a method by its class and a nested function by its enclosing function', () => {
    expect(
      unitsOf(
        [
          'class Store {',
          '  save() {}',
          '  get size() { return 1; }',
          '  constructor() {}',
          '}',
          'class Other { save() {} }',
          'function outer() {',
          '  function inner() {}',
          '}',
        ].join('\n'),
      ),
    ).toEqual([
      'function 2 Store.save',
      'function 3 Store.size',
      'function 4 Store.constructor',
      'function 6 Other.save',
      'function 7 outer',
      'function 8 outer.inner',
    ]);
  });

  it('names an anonymous function by its binding', () => {
    expect(
      unitsOf(
        [
          'const arrow = () => 1;',
          'const obj = { prop: () => 1, method() {}, nested: { deep: function () {} } };',
          'export default function () {}',
          'module.exports.legacy = function () {};',
          'class Widget { handler = () => 1; }',
          'const Holder = class { go() {} };',
          'const wrapped = (() => 1) as unknown;',
        ].join('\n'),
      ),
    ).toEqual([
      'function 1 arrow',
      'function 2 obj.prop',
      'function 2 obj.method',
      'function 2 obj.nested.deep',
      'function 3 default',
      'function 4 module.exports.legacy',
      'function 5 Widget.handler',
      'function 6 Holder.go',
      'function 7 wrapped',
    ]);
  });

  it('qualifies a callback by the named unit it sits in', () => {
    expect(
      unitsOf(
        [
          'function run() {',
          '  [1].map((value) => value);',
          '}',
          'setTimeout(() => {});',
          'const wire = () => [1].map(() => 1);',
        ].join('\n'),
      ),
    ).toEqual([
      'function 1 run',
      'function 2 run.<anonymous>',
      'function 4 <anonymous>',
      'function 5 wire',
      'function 5 wire.<anonymous>',
    ]);
  });

  it('numbers the second and later anonymous functions of one unit, so a name stays one function', () => {
    expect(
      unitsOf(
        [
          'function run() {',
          '  [1].map((value) => value);',
          '  [2].map((value) => value);',
          '  [3].map(function () { return 1; });',
          '}',
          'setTimeout(() => {});',
          'setTimeout(() => {});',
        ].join('\n'),
      ),
    ).toEqual([
      'function 1 run',
      'function 2 run.<anonymous>',
      'function 3 run.<anonymous#2>',
      'function 4 run.<anonymous#3>',
      'function 6 <anonymous>',
      'function 7 <anonymous#2>',
    ]);
  });

  it('makes a class field initializer and a static block units of their class', () => {
    expect(
      unitsOf(
        [
          'class Store {',
          '  mode = a ? 1 : 2;',
          '  static { init(); }',
          '  total = () => 1;',
          '}',
        ].join('\n'),
      ),
    ).toEqual([
      'initializer 2 Store.mode',
      'initializer 3 Store.<static>',
      'function 4 Store.total',
    ]);
  });

  it('leaves module-level statements without a unit', () => {
    expect(unitsOf('const mode = flag ? 1 : 2;\nif (mode) { console.log(mode); }\n')).toEqual([]);
  });
});

describe('functionUnits over curried functions', () => {
  it('counts a function whose whole body is another function once, under the outer name', () => {
    expect(
      unitsOf(
        [
          'export const wrap = (a: number) => (b: number) => {',
          '  return a + b;',
          '};',
          'const triple = (a) => (b) => (c) => a + b + c;',
          'foo((a) => (b) => b);',
        ].join('\n'),
      ),
    ).toEqual(['function 1 wrap', 'function 4 triple', 'function 5 <anonymous>']);
  });

  it('gives both functions a unit when the outer one has a body of its own', () => {
    expect(
      unitsOf(
        ['const wrap = (a) => {', '  const x = a;', '  return (b) => x + b;', '};'].join('\n'),
      ),
    ).toEqual(['function 1 wrap', 'function 3 wrap.<anonymous>']);
  });

  it('keeps a named inner function expression as its own unit', () => {
    expect(unitsOf('const wrap = (a) => function named(b) { return a + b; };')).toEqual([
      'function 1 wrap',
      'function 1 wrap.named',
    ]);
  });
});

describe('functionUnits over names it takes from the surrounding syntax', () => {
  it('reads a quoted method name, a parenthesized curried body and a default export', () => {
    expect(
      unitsOf(
        [
          "const api = { 'get item'() {} };",
          'const wrap = (a) => ((b) => a + b);',
          'export default (() => 1) as unknown;',
          'register(class { run() {} });',
          'register({ go() {} });',
        ].join('\n'),
      ),
    ).toEqual([
      'function 1 api.get item',
      'function 2 wrap',
      'function 3 default',
      'function 4 <anonymous>.run',
      'function 5 go',
    ]);
  });
});
