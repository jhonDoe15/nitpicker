import { describe, expect, it } from 'vitest';
import { typescriptApi } from '../../../../adapters/typed/typescript-program.mts';
import { memoryExtract } from '../../test-support/program-project.mts';
import type { AlignEnv, Hole } from '../typed/extract-types.mts';
import { NOT_A_TYPE, typePairStep } from './types.mts';

const ts = typescriptApi();
const DIFFERENT = 'the copies use different types';

function step(first: string, second: string, typeHoles = true) {
  const { env, units } = memoryExtract(
    `export function a(x: ${first}) {}\nexport function b(x: ${second}) {}\n`,
  );
  const [x, y] = units.map((unit) => unit.parameters[0]?.type);
  if (x === undefined || y === undefined) {
    throw new TypeError('A parameter has no type');
  }
  const holes = new Map<string, Hole>();
  const alignment: AlignEnv = {
    ...env,
    typeHoles,
    units,
    regions: units,
    written: [new Set(), new Set()],
    regionWrites: [new Set(), new Set()],
    forward: new Map(),
    backward: new Map(),
    holes,
    inputs: new Map(),
    typeSites: new Set(),
    pending: [],
  };
  const pending = () =>
    alignment.pending.map((pair) => pair.map((node) => ts.SyntaxKind[node.kind]));
  return { found: typePairStep(alignment, x, y), holes: holes.size, pending: pending() };
}

describe('typePairStep', () => {
  it.each([
    ['unions', 'string | number', 'string | boolean', 1],
    ['intersections', 'A & B', 'A & C', 1],
    ['tuples', '[string, A]', '[string, B]', 1],
    ['arrays', 'string[]', 'number[]', 1],
    ['parenthesized types', '(string)', '(number)', 1],
    ['type arguments', 'Box<string>', 'Box<number>', 1],
    ['simple names', 'A', 'B', 1],
    ['equal types', 'Box<A>', 'Box<A>', 0],
  ])('pairs %s', (_name, first, second, holes) => {
    const result = step(first, second);
    expect([result.found, result.holes]).toEqual([undefined, holes]);
  });

  it.each([
    ['unions of other lengths', 'string | number', 'string | number | boolean'],
    ['other generics', 'Box<string>', 'Bag<string>'],
    ['a function type', '() => void', 'string'],
    ['a generic and a plain name', 'Box<string>', 'Box'],
  ])('declines %s', (_name, first, second) => {
    expect(step(first, second).found).toBe(DIFFERENT);
  });

  it('compares types as text when types cannot become holes', () => {
    expect([
      step('Box<A>', 'Box<A>', false).found,
      step('Box<A>', 'Box<B>', false).found,
      step('string', 'number', false).found,
    ]).toEqual([undefined, DIFFERENT, NOT_A_TYPE]);
  });
});
