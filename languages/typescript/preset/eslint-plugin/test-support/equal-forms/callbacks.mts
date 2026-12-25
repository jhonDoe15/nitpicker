import type { Random } from './random.mts';
import { anyValue, EVEN_SHARE, type Rules } from './values.mts';

export type World = {
  readonly note: (entry: unknown) => void;
  readonly countCall: (name: string) => void;
  readonly change: () => void;
};

type Callback = (item: unknown, at?: number, all?: readonly unknown[]) => unknown;

const ANSWERS = 97;
const LISTED = 12;
const RARE = 5;
const PLACE_STEP = 3;
const HASH_START = 7;
const HASH_FACTOR = 31;
const HASH_LIMIT = 9973;
const SILENT = 'silent';

function keyOf(value: unknown): number {
  const text = Object.is(value, -0) ? '-0' : `${typeof value}:${String(value)}`;
  return Array.from(text).reduce(
    (sum, letter) => (sum * HASH_FACTOR + (letter.codePointAt(0) ?? 0)) % HASH_LIMIT,
    HASH_START,
  );
}

export function callbackFor(name: string, random: Random, rules: Rules, world: World): Callback {
  const answers = Array.from({ length: LISTED }, () => anyValue(random));
  const salt = random.below(ANSWERS);
  const loud = random.chance(EVEN_SHARE);
  const isSilent = rules.has(SILENT);
  const mayThrow = rules.breaks(SILENT) ? !loud : !isSilent;
  const readsPlace = rules.breaks('element-only') || !rules.has('element-only');
  return (item, at = 0, all = []) => {
    world.countCall(name);
    if (rules.breaks(SILENT) && loud) {
      world.note([name, item]);
    }
    if (rules.breaks('quiet')) {
      world.change();
    }
    const place = readsPlace ? at * PLACE_STEP + all.length : 0;
    const key = keyOf(item) + salt + place;
    if (mayThrow && key % RARE === 0) {
      throw new TypeError(`${name} on ${String(item)}`);
    }
    return answers[key % LISTED];
  };
}

export function valueReader(wanted: unknown, rules: Rules, world: World): () => unknown {
  let reads = 0;
  return () => {
    reads += 1;
    if (rules.breaks('fixed')) {
      world.note('read');
      return reads % 2 === 0 ? wanted : 'b';
    }
    if (rules.breaks('effect-free')) {
      world.change();
    }
    return wanted;
  };
}
