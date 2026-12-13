// Random questions over fixed-width numbers (Java, Kotlin and Go `byte`, `short`, `char`, `int`, `long`, and
// unsigned widths), built from a seed: wrap-around sums and products, division and remainder, shifts, masks, casts,
// `abs`, choices, value models and plain numbers mixed in. The `bits` profile of expected.mts. A name keeps one
// width (its width is part of the name): the engine leaves a leaf read at two widths open.
import type { Term } from '../../../shared/logic/typed/term-types.mts';
import type { Question } from './questions.mts';

type Width = { readonly bits: number; readonly signed: boolean };

const WIDTHS: readonly Width[] = [
  { bits: 32, signed: true },
  { bits: 32, signed: true },
  { bits: 64, signed: true },
  { bits: 64, signed: true },
  { bits: 8, signed: true },
  { bits: 16, signed: true },
  { bits: 16, signed: false },
  { bits: 32, signed: false },
  { bits: 8, signed: false },
];
const SIZE: Width = { bits: 32, signed: true };
const RELATIONS = ['<', '<=', '>', '>='];
const EQUALITIES = ['===', '!=='];
const ARITHMETIC = ['+', '-', '*', '+', '-', '*', '/', '%', '&', '|', '^', '<<', '>>', '>>>'];
const EDGES = ['0', '1', '-1', '2', '3', '7', '10', '31', '32', '63', '64', '100', '127', '128', '255', '65535'];
const FAR = ['2147483647', '-2147483648', '2147483648', '4294967295', '9223372036854775807', '-9223372036854775808'];

function term(kind: string, value: string | undefined, children: Term[], width?: Width): Term {
  const marks = width === undefined ? {} : { bits: width.bits, ...(width.signed ? { signed: true as const } : {}) };
  return { kind, value, children, range: undefined, ...marks };
}

export function vectorQuestions(seed: number): () => Question {
  let state = seed >>> 0;
  function random(): number {
    state = (state + 0x6d2b79f5) >>> 0;
    let mixed = state;
    mixed = Math.imul(mixed ^ (mixed >>> 15), mixed | 1);
    mixed ^= mixed + Math.imul(mixed ^ (mixed >>> 7), mixed | 61);
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4_294_967_296;
  }
  const pick = <Item,>(items: readonly Item[]): Item => items[Math.floor(random() * items.length)] as Item;
  const chance = (share: number): boolean => random() < share;
  let width: Width = { bits: 32, signed: true };
  const literal = (): Term => term('literal', chance(0.85) ? pick(EDGES) : pick(FAR), [], width);
  function leaf(): Term {
    const roll = random();
    if (roll < 0.55) return term('name', `${pick(['a', 'b', 'n'])}${String(width.bits)}`, [], width);
    if (roll < 0.65) {
      const owner = term('name', pick(['list', 'items']), []);
      return { ...term('member', 'size', [owner], SIZE), model: 'size' };
    }
    if (roll < 0.72) return term('name', pick(['x', 'y']), []);
    return literal();
  }
  function value(depth: number): Term {
    const roll = random();
    if (depth <= 0 || roll < 0.4) return leaf();
    if (roll < 0.75) {
      const operator = pick(ARITHMETIC);
      const right = operator.startsWith('<') || operator.startsWith('>') || chance(0.5) ? literal() : value(depth - 1);
      return term('binary', operator, [value(depth - 1), right], width);
    }
    if (roll < 0.82) return term('unary', pick(['-', '~']), [value(depth - 1)], width);
    if (roll < 0.88) {
      const inner = width;
      width = pick(WIDTHS);
      const operand = value(depth - 1);
      width = inner;
      return term('cast', 'cast', [operand], width);
    }
    if (roll < 0.94) return term('abs', undefined, [value(depth - 1)], width);
    return term('conditional', undefined, [comparison(0), value(depth - 1), value(depth - 1)], width);
  }
  function comparison(depth: number): Term {
    width = pick(WIDTHS);
    const left = value(depth);
    if (chance(0.3)) width = pick(WIDTHS);
    const right = chance(0.5) ? literal() : value(depth);
    return term('binary', chance(0.7) ? pick(RELATIONS) : pick(EQUALITIES), [left, right]);
  }
  function condition(depth: number): Term {
    const roll = random();
    if (depth <= 0 || roll < 0.6) return chance(0.2) ? term('unary', '!', [comparison(2)]) : comparison(2);
    if (roll < 0.9) return term('logical', pick(['&&', '||']), [condition(depth - 1), condition(depth - 1)]);
    return term('unary', '!', [condition(depth - 1)]);
  }
  return () => {
    const conditions = Array.from({ length: Math.floor(random() * 4) }, () => condition(1));
    const query = condition(1);
    const roll = random();
    if (roll < 0.6) return { conditions, query, options: {} };
    if (roll < 0.85) return { conditions, query, options: { nonZeroDivisors: true } };
    return { conditions, query, options: roll < 0.93 ? { integers: true } : { sameCalls: true } };
  };
}
