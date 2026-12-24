import { describe, expect, it } from 'vitest';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import { memoryExtract } from '../test-support/program-project.mts';
import {
  holeArgumentText,
  holeParameterText,
  nameHoles,
  nameTypeHoles,
  symbolTypeString,
  topLevelStatement,
} from './render.mts';
import { descendants } from './syntax.mts';
import type { Hole, NamedHole } from './typed/extract-types.mts';

const ts = typescriptApi();
const SOURCE = [
  'export function a(count: number, label: string) {',
  "  const total = 10; const config = { retries: 3, 'a b': 4 }; use(count, label, true, false,",
  '    { x: 1 }, `t`, count + 1, -2);',
  '}',
  'export function b() {}',
].join('\n');

function world() {
  const { env, units } = memoryExtract(SOURCE);
  const nodes = descendants(units[0]);
  function node(text: string) {
    const found = nodes.find((part) => ts.isExpression(part) && part.getText() === text);
    if (found === undefined) {
      throw new TypeError(`No expression ${text}`);
    }
    return found;
  }
  function hole(kind: Hole['kind'], first: string, second = first): NamedHole {
    return { key: first, kind, name: 'h', occurrences: [{ a: node(first), b: node(second) }] };
  }
  return { env, units, node, hole };
}

describe('nameHoles', () => {
  it('names a hole after its variable, property or identifier', () => {
    const { hole } = world();
    const holes = ['10', '3', '4', 'count'].map((text) => hole('literal', text));
    expect(nameHoles(holes, new Set(['count']))?.map(({ name }) => name)).toEqual([
      'total',
      'retries',
      'value',
      'countValue',
    ]);
  });
});

describe('nameTypeHoles', () => {
  it('names type holes with the free type parameter names', () => {
    const { hole } = world();
    const holes = [hole('type', '10'), hole('type', '3')];
    expect(nameTypeHoles(holes, new Set(['T']))?.map(({ name }) => name)).toEqual(['U', 'V']);
  });

  it('gives up when there are more holes than names', () => {
    const { hole } = world();
    const holes = Array.from({ length: 28 }, () => hole('type', '10'));
    expect(nameTypeHoles(holes, new Set())).toBeUndefined();
  });
});

describe('holeParameterText', () => {
  const typed = { typed: true, precise: true };

  it.each([
    ['number literals', 'literal', '10', '3', 'h: 10 | 3'],
    ['template literals', 'literal', '`t`', '`t`', 'h: `t`'],
    ['boolean literals', 'literal', 'true', 'false', 'h: boolean'],
    ['parameters', 'parameter', 'count', 'label', 'h: number | string'],
    ['thunks of one type', 'thunk', 'count + 1', '-2', 'h: () => number'],
    ['thunks of two types', 'thunk', 'count', 'label', 'h: () => (number | string)'],
  ] as const)('types %s', (_name, kind, first, second, text) => {
    const { env, hole } = world();
    expect(holeParameterText(hole(kind, first, second), env.checker, typed)).toBe(text);
  });

  it('is the bare name in JavaScript', () => {
    const { env, hole } = world();
    const options = { typed: false, precise: true };
    expect(holeParameterText(hole('literal', '10'), env.checker, options)).toBe('h');
  });
});

describe('holeArgumentText', () => {
  it('wraps thunks, and parenthesizes an object literal', () => {
    const { env, hole } = world();
    const thunk = hole('thunk', '{ x: 1 }', 'count + 1');
    expect([
      holeArgumentText(thunk, 0, env.sourceFile),
      holeArgumentText(thunk, 1, env.sourceFile),
      holeArgumentText(hole('literal', '10'), 0, env.sourceFile),
    ]).toEqual(['() => ({ x: 1 })', '() => count + 1', '10']);
  });
});

describe('symbolTypeString', () => {
  it('is unknown without a symbol', () => {
    const { env } = world();
    expect(symbolTypeString(env.checker, undefined)).toBe('unknown');
  });
});

describe('topLevelStatement', () => {
  it('is the statement of the file that holds the node', () => {
    const { units, node } = world();
    expect([topLevelStatement(node('10')), topLevelStatement(units[0])]).toEqual([
      units[0],
      units[0],
    ]);
  });
});
