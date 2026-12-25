import type { Random } from './random.mts';

const SPECIAL = [0, -0, 1, Number.NaN, '', 'a', '1', 'length', null, undefined, true, false];
const KEYS = ['a', '1', 'b', 'length', ''];
const LONGEST = 6;
const HOLE_SHARE = 0.25;
export const EVEN_SHARE = 0.5;

export type Rules = {
  readonly has: (condition: string) => boolean;
  readonly breaks: (condition: string) => boolean;
};

type Step<Result> = (value: unknown, at: number, all: unknown[]) => Result;

function tailOf(list: readonly unknown[]): unknown[] {
  return Array.from({ length: Math.max(list.length - 1, 0) }, (_, at) => list[at + 1]);
}

const HEADLESS_METHODS = {
  filter(this: unknown[], test: Step<unknown>): unknown[] {
    return tailOf(this).filter(test);
  },
  map(this: unknown[], change: Step<unknown>): unknown[] {
    return tailOf(this).map(change);
  },
  slice(this: unknown[]): unknown[] {
    return tailOf(this);
  },
  toReversed(this: unknown[]): unknown[] {
    return tailOf(this).toReversed();
  },
  [Symbol.iterator](this: unknown[]): ArrayIterator<unknown> {
    return tailOf(this)[Symbol.iterator]();
  },
};

export function anyValue(random: Random): unknown {
  return random.pick(SPECIAL);
}

export function listFor(random: Random, rules: Rules): unknown[] {
  const list: unknown[] = [];
  list.length = random.below(LONGEST);
  const canHaveHoles = rules.breaks('dense') || !rules.has('dense');
  for (const at of list.keys()) {
    if (!(canHaveHoles && random.chance(HOLE_SHARE))) {
      list[at] = anyValue(random);
    }
  }
  return rules.breaks('array') ? Object.assign(list, HEADLESS_METHODS) : list;
}

export function objectFor(random: Random, rules: Rules): object {
  const keys = KEYS.filter(() => random.chance(EVEN_SHARE));
  if (rules.breaks('plain-object')) {
    return random.pick([keys, () => keys, new Error('a')]) ?? keys;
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
  return rules.has('set') || random.chance(EVEN_SHARE) ? new Set(values) : new Map(entries);
}

const PIECES = ['a', '', '\n', '\r\n', '\n\n', 'b c'];
const SEPARATORS = ['\n', '', /\r?\n/u, /(\n)/u, /\n*/u, '\n\n'];

export function textFor(random: Random, rules: Rules): unknown {
  const text = Array.from({ length: random.below(LONGEST) }, () => random.pick(PIECES)).join('');
  return rules.breaks('text') ? { split: (_: unknown, limit?: number) => [limit, text] } : text;
}

export function separatorFor(random: Random): unknown {
  return random.pick(SEPARATORS);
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
