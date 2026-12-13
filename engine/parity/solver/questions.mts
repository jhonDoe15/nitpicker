// Random questions for the engine's solver, built from a seed. Each profile leans on one part of what
// `shared/logic` asks: sums of whole numbers, real numbers with not-a-number flags, a mix of both, one product of
// two unknowns, many conditions, and (the `products` stress profile) several nested products.
import type { Term } from '../../../shared/logic/typed/term-types.mts';

export type Profile = 'whole' | 'real' | 'mixed' | 'product' | 'many' | 'products';
export type Question = { conditions: Term[]; query: Term; options: { integers?: true; sameCalls?: true; nonZeroDivisors?: true } };

const RELATIONS = ['<', '<=', '>', '>='];
const EQUALITIES = ['===', '!=='];

function term(kind: string, value?: string, children: Term[] = [], marks: Partial<Term> = {}): Term {
  return { kind, value, children, range: undefined, ...marks };
}

const literal = (value: number | string): Term => term('literal', String(value));
const name = (value: string): Term => term('name', value);
const binary = (operator: string, left: Term, right: Term): Term => term('binary', operator, [left, right]);
const negative = (operand: Term): Term => term('unary', '-', [operand]);
const not = (operand: Term): Term => term('unary', '!', [operand]);
const size = (owner: string, property: string): Term => term('member', property, [name(owner)], { model: 'size' });
const SIZES = [size('items', 'length'), size('list', 'size'), size('m', 'size')];
const INDEX = term('call', undefined, [term('member', 'indexOf', [name('s')]), literal('"a"')], { model: 'index' });
const RANDOM = term('call', undefined, [term('member', 'random', [name('Math')])], { model: 'random' });
const absolute = (of: string): Term =>
  term('call', undefined, [term('member', 'abs', [name('Math')]), name(of)], { model: 'absolute' });
const wholeName = (value: string): Term => ({ ...name(value), integer: true });

export function questions(profile: Profile, seed: number): () => Question {
  let state = seed >>> 0;
  let productUsed = false;
  function random(): number {
    state = (state + 0x6d2b79f5) >>> 0;
    let mixed = state;
    mixed = Math.imul(mixed ^ (mixed >>> 15), mixed | 1);
    mixed ^= mixed + Math.imul(mixed ^ (mixed >>> 7), mixed | 61);
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4_294_967_296;
  }
  const pick = <Item,>(items: readonly Item[]): Item => items[Math.floor(random() * items.length)] as Item;
  const chance = (share: number): boolean => random() < share;
  function smallWhole(): Term {
    const value = literal(pick([0, 0, 1, 1, 2, 2, 3, 4, 5, 6, 7, 10]));
    return chance(0.15) ? negative(value) : value;
  }
  function wholeAtom(): Term {
    const roll = random();
    if (roll < 0.6) return pick(SIZES);
    if (roll < 0.75) return INDEX;
    return roll < 0.9 ? wholeName(pick(['i', 'j'])) : smallWhole();
  }
  function oneProduct(): Term {
    if (productUsed) return wholeAtom();
    productUsed = true;
    const side = (): Term => {
      const atom = pick([...SIZES, INDEX, wholeName('i')]);
      return chance(0.25) ? binary(pick(['+', '-']), atom, smallWhole()) : atom;
    };
    return binary('*', side(), side());
  }
  function flatWhole(): Term {
    const roll = random();
    if (roll < 0.5) return wholeAtom();
    if (roll < 0.62) return binary(pick(['+', '-']), wholeAtom(), smallWhole());
    return roll < 0.7 ? binary('*', smallWhole(), wholeAtom()) : oneProduct();
  }
  function whole(depth: number): Term {
    if (profile === 'product') return flatWhole();
    const roll = random();
    const products = profile === 'products' ? 0.35 : 0;
    if (depth <= 0 || roll < 0.45) return wholeAtom();
    if (roll < 0.55) return binary('*', smallWhole(), whole(depth - 1));
    if (roll < 0.55 + products) return binary('*', whole(depth - 1), whole(depth - 1));
    if (roll < 0.9) return binary(pick(['+', '-']), whole(depth - 1), chance(0.5) ? smallWhole() : whole(depth - 1));
    if (roll < 0.94) return negative(whole(depth - 1));
    return term('conditional', undefined, [comparison(), whole(depth - 1), whole(depth - 1)]);
  }
  function real(): Term {
    const roll = random();
    if (roll < 0.5) return name(pick(['x', 'y', 'z']));
    if (roll < 0.6) return term('member', 'a', [name('x')]);
    if (roll < 0.7) return absolute(pick(['x', 'y']));
    if (roll < 0.8) return RANDOM;
    if (roll < 0.9) return literal(pick([0, 1, 2, 3, 0.5, 1.5, 5, 10]));
    return roll < 0.95 ? literal(pick(['"a"', '"b"', 'null', 'true', '5n'])) : term('call', undefined, [name('f')]);
  }
  function operand(): Term {
    const reals = { real: 0.85, mixed: 0.5 }[profile as string] ?? 0.07;
    return chance(reals) ? real() : whole(profile === 'real' ? 1 : 2);
  }
  function comparison(): Term {
    const roll = random();
    const left = operand();
    const right = chance(0.45) ? smallWhole() : operand();
    if (roll < 0.65) return binary(pick(RELATIONS), left, right);
    if (roll < 0.93) return binary(pick(EQUALITIES), left, right);
    return roll < 0.97 ? name(pick(['p', 'q'])) : binary('==', left, right);
  }
  function condition(depth: number): Term {
    const roll = random();
    if (depth <= 0 || roll < 0.55) return chance(0.2) ? not(comparison()) : comparison();
    if (roll < 0.65) return not(condition(depth - 1));
    if (roll < 0.96) return term('logical', pick(['&&', '||']), [condition(depth - 1), condition(depth - 1)]);
    return term('conditional', undefined, [condition(depth - 1), condition(depth - 1), condition(depth - 1)]);
  }
  return () => {
    productUsed = false;
    const many = profile === 'many';
    const count = many ? 6 + Math.floor(random() * 18) : 1 + Math.floor(random() * 5);
    const conditions = Array.from({ length: count }, () => condition(many ? 1 : 2));
    const first = conditions[0] as Term;
    const again = chance(0.3) && conditions.length > 1;
    const query = again ? pick([first, not(first), binary(pick(RELATIONS), operand(), smallWhole())]) : condition(1);
    const roll = random();
    if (roll < 0.8) return { conditions, query, options: {} };
    if (roll < 0.92) return { conditions, query, options: { integers: true } };
    return { conditions, query, options: roll < 0.96 ? { sameCalls: true } : { integers: true, sameCalls: true } };
  };
}
