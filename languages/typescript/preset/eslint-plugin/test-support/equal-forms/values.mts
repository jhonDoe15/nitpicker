import type { Random } from './random.mts';

const SPECIAL = [0, -0, 1, Number.NaN, '', 'a', '1', 'length', null, undefined, true, false];
const KEYS = ['a', '1', 'b', 'length', ''];
const LONGEST = 6;
const HOLE_SHARE = 0.25;

export type Rules = {
  readonly has: (condition: string) => boolean;
  readonly breaks: (condition: string) => boolean;
};

export class Headless extends Array<unknown> {
  static override get [Symbol.species]() {
    return Array;
  }

  #tail(): unknown[] {
    return Array.from({ length: Math.max(this.length - 1, 0) }, (_, at) => this[at + 1]);
  }

  override filter(...given: Parameters<unknown[]['filter']>): unknown[] {
    return this.#tail().filter(...given);
  }

  override map<U>(...given: Parameters<typeof Array.prototype.map<U>>): U[] {
    return this.#tail().map(...(given as [(value: unknown) => U]));
  }

  override slice(): unknown[] {
    return this.#tail();
  }

  override toReversed(): unknown[] {
    return this.#tail().toReversed();
  }

  override [Symbol.iterator](): ArrayIterator<unknown> {
    return this.#tail()[Symbol.iterator]();
  }
}

export function anyValue(random: Random): unknown {
  return random.pick(SPECIAL);
}

export function listFor(random: Random, rules: Rules): unknown[] {
  const list: unknown[] = rules.breaks('array') ? new Headless() : [];
  const length = random.below(LONGEST);
  const canHaveHoles = rules.breaks('dense') || !rules.has('dense');
  for (let at = 0; at < length; at += 1) {
    if (!(canHaveHoles && random.chance(HOLE_SHARE))) {
      list[at] = anyValue(random);
    }
  }
  list.length = length;
  return list;
}

export function objectFor(random: Random, rules: Rules): object {
  const keys = KEYS.filter(() => random.chance(0.5));
  if (rules.breaks('plain-object')) {
    return random.pick([keys, () => keys, new Error('a')]);
  }
  return Object.fromEntries(keys.map((key) => [key, anyValue(random)]));
}

export function collectionFor(random: Random, rules: Rules): object {
  const values = Array.from({ length: random.below(LONGEST) }, () => anyValue(random));
  const entries = values.map((value) => [value, anyValue(random)] as const);
  if (rules.breaks('map-or-set')) {
    return new URLSearchParams(values.map((value) => [String(value), 'x']));
  }
  if (rules.breaks('set')) {
    return new Map(entries);
  }
  return rules.has('set') || random.chance(0.5) ? new Set(values) : new Map(entries);
}

export function wantedFor(random: Random, rules: Rules): unknown {
  if (rules.breaks('string')) {
    return 1;
  }
  if (rules.breaks('not-nan')) {
    return Number.NaN;
  }
  if (rules.breaks('not-undefined')) {
    return undefined;
  }
  if (rules.has('string')) {
    return random.pick(KEYS);
  }
  const wanted = anyValue(random);
  const unwanted =
    (rules.has('not-nan') && Number.isNaN(wanted)) ||
    (rules.has('not-undefined') && wanted === undefined);
  return unwanted ? 'a' : wanted;
}
