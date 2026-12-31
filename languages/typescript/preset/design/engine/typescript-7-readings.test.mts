import { describe, expect, it } from 'vitest';
import { factsOfFiles } from '../test-support/project.mts';

describe('scripts that TypeScript 7 reads in its own way', () => {
  it.each([
    ['function(string): number', 'Function'],
    ['NaN', 'NaN'],
    ['{ a: number }', '{a:number;}'],
    ['sizes', 'sizes'],
    ["import('./case.js')", 'any'],
    ['...string', 'string[]'],
  ])('names the documented parameter type {%s} as the compiler does', (written, type) => {
    const source = `const sizes = 1;\n/** @param {${written}} f */\nexport function g(f) { return [f, sizes]; }`;
    const { callables } = factsOfFiles({ 'src/case.js': source });

    expect(callables.find(({ name }) => name === 'g')?.params).toEqual([{ name: 'f', type }]);
  });

  it('takes a name given to exports as exported', () => {
    const { callables } = factsOfFiles({ 'src/case.js': 'function f() {}\nexports.f = f;' });

    expect(callables.map(({ name, exported }) => [name, exported])).toEqual([['f', true]]);
  });

  it.each([
    ['a computed name', 'export class K { constructor(key) { this[key] = 1; this.a = 1; } }'],
    [
      'another name for this',
      'export class K { constructor() { const self = this; self.b = 1; this.a = 1; } }',
    ],
    ['a prototype', 'export class K { constructor() { this.a = 1; } }\nK.prototype.b = 1;'],
  ])('lists the fields assigned to this, without those set through %s', (_, source) => {
    const { types } = factsOfFiles({ 'src/case.js': source });

    expect(types.find(({ name }) => name === 'K')?.fields).toEqual([{ name: 'a' }]);
  });
});
