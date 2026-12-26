import ts from 'typescript';
import { describe, expect, it } from 'vitest';
import { fileDefinitions } from './definitions.mts';
import type { Definition } from '../typed/syntax-types.mts';

function definitionsOf(text: string, fileName = 'a.tsx'): Definition[] {
  return fileDefinitions(ts.createSourceFile(fileName, text, ts.ScriptTarget.Latest, true));
}

function keyOf(text: string): string | undefined {
  return definitionsOf(text)[0]?.text;
}

describe('definition text', () => {
  it('ignore whitespace, comments, doc comments, quote style and the export keyword', () => {
    const plain = keyOf("const LIMIT = ['a', 1];");
    expect(keyOf('/** limit */\nexport const LIMIT = [\n  "a", // first\n  1,\n];')).toBe(plain);
    expect(keyOf("const LIMIT = ['a', 2];")).not.toBe(plain);
  });

  it('expose the normalized tokens of the parameters and body that the text is made of', () => {
    const [definition] = definitionsOf(
      '/** sum */\nfunction sum(a: number,) {\n  return a + 1;\n}',
    );

    expect(definition?.tokens.slice(0, 5)).toEqual(['a', ':', 'number', '{', 'return']);
    expect(definition?.text).toBe(`function|${definition?.tokens.join(' ') ?? ''}`);
  });

  it('compare a function declaration and a function expression by parameters and body', () => {
    const declaration = keyOf('function total(a: number) { return a + 1; }');
    expect(keyOf('export const total = function (a: number) {\n  return a + 1;\n};')).toBe(
      declaration,
    );
    expect(keyOf('function total(a: number) { return a + 2; }')).not.toBe(declaration);
    expect(keyOf('function total(a: string) { return a + 1; }')).not.toBe(declaration);
    expect(keyOf('async function total(a: number) { return a + 1; }')).not.toBe(declaration);
    expect(keyOf('const total = (a: number) => { return a + 1; };')).not.toBe(declaration);
  });

  it('count the type annotation of an arrow function constant in its text', () => {
    const [annotated] = definitionsOf('const total: Calc = (a: number) => a + 1;');

    expect(annotated?.tokens.slice(0, 3)).toEqual(['Calc', 'a', ':']);
    expect(annotated?.text).not.toBe(keyOf('const total = (a: number) => a + 1;'));
  });

  it('compare type aliases by their type', () => {
    expect(keyOf('export type Id = { value: string };')).toBe(
      keyOf('type Id = {\n  value: string;\n}'),
    );
    expect(keyOf('type Id = { value: number };')).not.toBe(keyOf('type Id = { value: string };'));
  });

  it('ignore semicolons and trailing commas', () => {
    expect(keyOf('const LIMIT = { a: 1, b: [1, 2,], };')).toBe(
      keyOf('const LIMIT = { a: 1, b: [1, 2] }'),
    );
  });

  it('expose untyped tokens without type annotations, type arguments, assertions or markers', () => {
    const untyped = definitionsOf(
      [
        'class Store extends Base {',
        '  items = new Map();',
        '  constructor(seed) { super(); this.items = seed; }',
        '  get(key, fallback) { return this.items.get(key) ?? fallback; }',
        '}',
        'function pick(store, key) {',
        '  const found = store.get(key, []);',
        '  return found.length > 0 ? found : undefined;',
        '}',
      ].join('\n'),
      'a.js',
    );
    const typed = definitionsOf(
      [
        'interface Shelf { size: number }',
        'export abstract class Store<T> extends Base<T> implements Shelf {',
        '  private readonly items: Map<string, T> = new Map<string, T>();',
        '  declare size: number;',
        '  [key: string]: unknown;',
        '  constructor(seed: Map<string, T>);',
        '  public constructor(seed: Map<string, T>) { super(); this.items = seed; }',
        '  override get<K extends string>(key: K, fallback?: T): T | undefined {',
        '    return this.items.get(key) ?? fallback;',
        '  }',
        '}',
        'function pick(store: Store<string[]>, key: string): string[] | undefined;',
        'function pick<T>(store: Store<T[]>, key: string): T[] | undefined {',
        '  type Found = T[];',
        '  const found: Found = store.get<string>(key, [] as T[])! satisfies Found;',
        '  return found.length > 0 ? <Found>found : undefined;',
        '}',
      ].join('\n'),
      'a.ts',
    );

    const code = typed.filter(({ kind }) => kind !== 'interface');

    expect(code.map(({ untypedTokens }) => untypedTokens)).toEqual(
      untyped.map(({ tokens }) => tokens),
    );
    expect(code.map(({ tokens }) => tokens)).not.toEqual(untyped.map(({ tokens }) => tokens));
  });

  it('drop the parentheses a typed arrow parameter or a wrapped assertion needs', () => {
    const untyped = definitionsOf(
      'function f(a, b, c) { return a.map(x => b ? x : c).map((y) => y + 1); }',
      'a.js',
    );
    const typed = definitionsOf(
      [
        'function f(this: Window, a: number[], b: boolean, c: number) {',
        '  declare const hidden: number;',
        '  return a.map((x: number): number => b ? (x as number) : (c satisfies number))',
        '    .map((y) => y + 1);',
        '}',
      ].join('\n'),
      'a.ts',
    );

    expect(typed[0]?.untypedTokens).toEqual(untyped[0]?.untypedTokens);
  });

  it('keep optional chaining, conditionals and comparisons in the untyped tokens', () => {
    const [definition] = definitionsOf(
      'function at(list, index) { return list?.[index] ?? (index < 0 ? !list : list > 1); }',
      'a.js',
    );

    expect(definition?.untypedTokens).toEqual(definition?.tokens);
  });

  it('include the overload signatures of a function', () => {
    const body = 'function pick(a: unknown) {\n  return a;\n}';
    const plain = definitionsOf(body)[0]?.text;
    const overloaded = definitionsOf(`function pick(a: string): string;\n${body}`);

    expect(overloaded).toHaveLength(1);
    expect(overloaded[0]?.text).not.toBe(plain);
  });
});

describe('free identifiers', () => {
  function freeOf(text: string) {
    return definitionsOf(text)
      .at(-1)
      ?.free.map(({ name, binding }) => [name, binding.kind]);
  }

  it('resolve to the import they read, or to a top-level declaration of the file', () => {
    const free = freeOf(
      "import { db } from './db';\nconst limit = 3;\nfunction count() {\n  return db.size + limit;\n}",
    );

    expect(free).toEqual([
      ['db', 'import'],
      ['limit', 'local'],
    ]);
  });

  it('skip names the definition declares, property names and globals', () => {
    expect(
      freeOf(
        [
          "import { item, size } from './db';",
          'function count(item: number) {',
          '  const total = item + Math.max(1, 2);',
          '  return { size: total }.size;',
          '}',
        ].join('\n'),
      ),
    ).toEqual([]);
  });

  it('carry what an import binds: named, default and namespace', () => {
    const [definition] = definitionsOf(
      [
        "import one, * as two from './a';",
        "import { three as four } from './b';",
        'export const f = () => [one, two, four];',
      ].join('\n'),
    ).slice(-1);

    expect(
      definition?.free.map(({ name, binding }) => [
        name,
        binding.kind === 'import' ? binding.imported : undefined,
      ]),
    ).toEqual([
      ['four', 'three'],
      ['one', 'default'],
      ['two', '*'],
    ]);
  });
});

describe('definition facts', () => {
  it('count the lines and tokens of a declaration, and mark a default export', () => {
    const [definition] = definitionsOf('export default function Page() {\n  return 1;\n}\n');

    const { name, exported, isDefault, lines, size } = definition ?? {};

    expect({ name, exported, isDefault, lines, size }).toEqual({
      name: 'Page',
      exported: true,
      isDefault: true,
      lines: 3,
      size: 5,
    });
    expect(definitionsOf('export function Page() {}')[0]?.isDefault).toBe(false);
  });
});

describe('definition kinds', () => {
  it('lists functions, consts, types, classes, interfaces and enums with their line and export', () => {
    const definitions = definitionsOf(
      [
        'export function a() {}',
        'const b = () => 1;',
        'export const c = 1;',
        'type D = string;',
        'export class E {}',
        'interface F {}',
        'enum G {}',
        'let h = 1;',
        'function overload(): void;',
        'export default function () {}',
      ].join('\n'),
    );

    expect(
      definitions.map(({ name, kind, exported, line }) => [name, kind, exported, line]),
    ).toEqual([
      ['a', 'function', true, 1],
      ['b', 'function', false, 2],
      ['c', 'const', true, 3],
      ['D', 'type', false, 4],
      ['E', 'class', true, 5],
      ['F', 'interface', false, 6],
      ['G', 'enum', false, 7],
    ]);
  });

  it.each([
    ['1'],
    ["'text'"],
    ['10n'],
    ['true'],
    ['/ab+/u'],
    ['`plain`'],
    ['-1'],
    ["[1, 'a', [true]]"],
    ["{ a: 1, 'b-c': 'x', 2: [3] }"],
    ['{ a: 1 } as const'],
    ['[1, 2] satisfies number[]'],
  ])('treats %s as a literal-only value', (initializer) => {
    expect(definitionsOf(`const X = ${initializer};`)[0]?.literal).toBe(true);
  });

  it.each([
    ['compute()'],
    ['`a${b}`'],
    ['other'],
    ['[...items]'],
    ['{ a }'],
    ['{ [key]: 1 }'],
    ['{ method() {} }'],
    ['new Date()'],
    ['null'],
  ])('does not treat %s as a literal-only value', (initializer) => {
    expect(definitionsOf(`const X = ${initializer};`)[0]?.literal).toBe(false);
  });

  it('marks functions and memo or forwardRef wrappers as component candidates', () => {
    const definitions = definitionsOf(
      [
        'const A = memo(function () { return null; });',
        'const B = React.forwardRef((props, ref) => null);',
        'const C = memo(forwardRef(() => null));',
        'const D = other(() => null);',
        'const E = 5;',
      ].join('\n'),
    );

    expect(definitions.map(({ component }) => component)).toEqual([true, true, true, false, false]);
  });

  it('leaves out named statements that define nothing to compare', () => {
    expect(definitionsOf('export as namespace Foo;\nnamespace N {}\n', 'a.d.ts')).toEqual([]);
  });

  it('keeps the trimmed JSX text and marks a generator', () => {
    const [view, steps] = definitionsOf(
      'function View() {\n  return <p>  one\n   two </p>;\n}\nfunction* steps() {}\n',
    );

    expect(view?.tokens.filter((token) => token.startsWith('one'))).toEqual(['one two']);
    expect(steps?.text).toBe('function:gen|{ }');
  });

  it.each([
    ['function f() { function g(this: Window) {} }', 'function f() { function g() {} }'],
    ['function f() { function g(this: Window, a) {} }', 'function f() { function g(a) {} }'],
  ])('drops the this parameter of %s from the untyped tokens', (typed, plain) => {
    expect(definitionsOf(typed)[0]?.untypedTokens).toEqual(
      definitionsOf(plain, 'a.js')[0]?.untypedTokens,
    );
  });
});
