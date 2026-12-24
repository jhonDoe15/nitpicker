import { describe, expect, it } from 'vitest';
import { typescriptApi } from '../../../../adapters/typed/typescript-program.mts';
import { NONE, on } from './tree-nodes.mts';
import { nearDuplicateUnitNodes, nearDuplicateUnits } from './units.mts';
import { outline, unitsOf } from './test-support/outline.mts';

const ts = typescriptApi();

function bodyOf(statement: string): string[] {
  const [unit] = unitsOf(`function f(a, b) { ${statement} }`, 'forms.tsx');
  return outline(unit?.tree).slice(outline(unit?.tree).indexOf('block') + 1);
}

describe('the near-duplicate tree of an expression', () => {
  it.each([
    ['(a, b);', ['evaluate', 'expression:comma', 'name:a', 'name:b']],
    ['++a;', ['evaluate', 'update:prefix++', 'name:a']],
    ['a?.();', ['evaluate', 'expression:optional-call', 'name:a']],
    ['a?.b;', ['evaluate', 'member:?.b', 'name:a']],
    ['a?.[b];', ['evaluate', 'expression:optional-index', 'name:a', 'name:b']],
    ['new a;', ['evaluate', 'new', 'type:a']],
  ])('reads %s', (statement, expected) => {
    expect(bodyOf(statement).slice(0, expected.length)).toEqual(expected);
  });

  it('tells a yield from a delegating yield', () => {
    const [unit] = unitsOf('function* f(a) { yield a; yield* a; }', 'forms.ts');

    expect(outline(unit?.tree).filter((entry) => entry.includes('yield'))).toEqual([
      'expression:yield',
      'expression:yield*',
    ]);
    expect([unit?.tree.kind, outline(unit?.tree)[0]]).toEqual(['function', 'function:*']);
  });

  it('keeps a private name tested with "in" as its text', () => {
    expect(bodyOf('#a in b;')).toEqual([
      'evaluate',
      'binary:in',
      'expression:PrivateIdentifier:#a',
      'name:b',
    ]);
  });
});

describe('the near-duplicate tree of an object, a pattern and an element', () => {
  it('names a member by its key, and keeps a computed key as a child', () => {
    const body = bodyOf("return { 'x': 1, 2: 3, [a]: 4, m() {}, o() };");

    expect(body.filter((entry) => entry.startsWith('expression:'))).toEqual([
      'expression:object',
      'expression:property:x',
      'expression:property:2',
      'expression:property-computed',
      'expression:method:m',
      'expression:method:o',
    ]);
  });

  it('reads a bare attribute as true, keeps text children and drops empty braces', () => {
    expect(bodyOf('return <A on>hi {} </A>;').slice(1)).toEqual([
      'expression:jsx:A',
      'expression:attribute:on',
      'literal:true',
      'literal:"hi"',
    ]);
  });

  it('marks renamed, computed and rest bindings', () => {
    const body = bodyOf('const { x: c, [a]: d, ...e } = b;');

    expect(body.filter((entry) => entry.startsWith('expression:binding'))).toEqual([
      'expression:binding:x',
      'expression:binding:[]',
      'expression:binding:...',
    ]);
  });

  it('wraps a parameter default and a rest parameter', () => {
    const [unit] = unitsOf('function f(a = 1, ...b) {}', 'forms.ts');

    expect(outline(unit?.tree).filter((entry) => entry.startsWith('expression:'))).toEqual([
      'expression:default',
      'expression:rest',
    ]);
  });
});

describe('the near-duplicate tree of a statement', () => {
  it('keeps the label of a break and leaves a bare break without one', () => {
    const body = bodyOf('x: for (;;) { break x; } for (;;) { break; }');

    expect(body.filter((entry) => entry.startsWith('break'))).toEqual(['break:x', 'break']);
  });

  it.each([
    ['for (a of b) {}', ['foreach', 'none', 'name:a', 'name:b', 'block']],
    ['for await (const a of b) {}', ['statement:for-await', 'name:a', 'name:b', 'block']],
    ['try {} catch {}', ['statement:try', 'block', 'statement:catch', 'none', 'block', 'none']],
    ['try {} finally {}', ['statement:try', 'block', 'none', 'block']],
    [
      'try {} catch (a) {}',
      ['statement:try', 'block', 'statement:catch', 'name:a', 'block', 'none'],
    ],
    ['function g(): void;', []],
  ])('reads %s', (statement, expected) => {
    expect(bodyOf(statement)).toEqual(expected);
  });

  it('calls a nested declaration that lost its name by "default"', () => {
    expect(bodyOf('export default function () {}').slice(0, 3)).toEqual([
      'declare',
      'none',
      'name:default',
    ]);
  });
});

describe('the names of near-duplicate units', () => {
  it('names default exports, anonymous functions and numeric members', () => {
    const text = [
      'export default function () {}',
      'export default () => 1;',
      'const o = { 1() {} };',
      'register(function () { const inner = () => 1; });',
    ].join('\n');

    expect(unitsOf(text, 'names.ts').map(({ name }) => name)).toEqual([
      'default',
      '<anonymous>',
      'o.1',
      'register()',
    ]);
  });

  it('lists no unit node for a declaration file', () => {
    const sourceFile = ts.createSourceFile('a.d.ts', 'declare function f(): void;', 99, true);

    expect([nearDuplicateUnitNodes(sourceFile), nearDuplicateUnits(sourceFile, 'a')]).toEqual([
      [],
      [],
    ]);
  });

  it('converts nothing for a node that is not the kind the converter is for', () => {
    const sourceFile = ts.createSourceFile('a.ts', '1;', ts.ScriptTarget.Latest, true);
    const convert = on(ts.isIdentifier, () => []);
    const context = {
      sourceFile,
      imported: new Map<string, string>(),
      name: () => NONE,
      typeOf: () => NONE,
      get: () => NONE,
      lambda: () => NONE,
    };

    expect(convert(sourceFile, context)).toBe(NONE);
  });
});
