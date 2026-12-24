import { describe, expect, it } from 'vitest';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import { memoryExtract } from '../test-support/program-project.mts';
import { addHole } from './holes.mts';
import { descendants } from './syntax.mts';
import { eachSide, type Hole, type HoleEnv } from './typed/extract-types.mts';
import { writesOf } from './writes.mts';

const ts = typescriptApi();

function side(name: string, expression: string): string {
  return [
    `export async function ${name}(shared: number, written: number) {`,
    '  written++;',
    '  let local = 1;',
    '  local = 2;',
    `  use(${expression});`,
    '}',
  ].join('\n');
}

function holeFor(first: string, second: string, { times = 1, wholeBody = false } = {}) {
  const source = `const outer = 1;\nconst other = 2;\n${side('a', first)}\n${side('b', second)}\n`;
  const { env, units } = memoryExtract(source);
  const calls = units.map((unit) => descendants(unit).filter((node) => ts.isCallExpression(node)));
  const used = eachSide([calls[0]?.at(0), calls[1]?.at(0)], (call) => {
    if (call?.arguments[0] === undefined) {
      throw new TypeError('The call has no argument');
    }
    return { statement: call.parent, argument: call.arguments[0] };
  });
  const regions = eachSide(used, ({ statement }) => (wholeBody ? statement.parent : statement));
  const writes = eachSide(units, (unit) => writesOf(unit, env.checker));
  const holes = new Map<string, Hole>();
  const holeEnv: HoleEnv = {
    checker: env.checker,
    sourceFile: env.sourceFile,
    units,
    regions,
    written: eachSide(writes, (list) => new Set(list.map(({ symbol }) => symbol))),
    regionWrites: eachSide(
      writes,
      (list, index) =>
        new Set(
          list
            .filter(({ node }) => node.pos >= regions[index].pos && node.end <= regions[index].end)
            .map(({ symbol }) => symbol),
        ),
    ),
    holes,
  };
  const problems = Array.from({ length: times }, () =>
    addHole(holeEnv, used[0].argument, used[1].argument),
  );
  return {
    problems,
    holes: [...holes.values()].map(({ kind, occurrences }) => [kind, occurrences.length]),
  };
}

describe('addHole', () => {
  it.each([
    ['two literals', '1', '2', 'literal'],
    ['two parameters that are never written', 'shared', 'shared + 0', 'thunk'],
    ['the same parameter', 'shared', '(shared)', 'thunk'],
    ['two module constants', 'outer', 'other', 'thunk'],
    ['a parameter written before the region', 'written', 'outer', 'thunk'],
    ['closures that declare what they read', '[1].map((x) => x)', '[2].map((y) => y)', 'thunk'],
  ])('makes a hole for %s', (_name, first, second, kind) => {
    expect(holeFor(first, second)).toEqual({ problems: [undefined], holes: [[kind, 1]] });
  });

  it('makes a parameter hole for stable parameters', () => {
    expect(holeFor('shared', 'shared')).toEqual({
      problems: [undefined],
      holes: [['parameter', 1]],
    });
  });

  it('adds an occurrence to a hole seen before', () => {
    expect(holeFor('1', '2', { times: 2 })).toEqual({
      problems: [undefined, undefined],
      holes: [['literal', 2]],
    });
  });

  it('declines a value that reads a local of the copied code', () => {
    const { problems } = holeFor('local', '2', { wholeBody: true });
    expect(problems).toEqual(['a differing value reads a local of the copied code']);
  });

  it.each([
    ['awaits', 'await outer', '2', 'a differing value awaits or yields'],
    [
      'reads a written variable',
      'local + (local = 3)',
      '2',
      'a differing value reads a variable the copied code writes',
    ],
  ])('declines a value that %s', (_name, first, second, problem) => {
    expect(holeFor(first, second).problems).toEqual([problem]);
  });
});
