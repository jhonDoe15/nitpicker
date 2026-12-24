import type { Random } from './random.mts';
import { anyValue, type Rules } from './values.mts';

export type World = {
  readonly log: unknown[];
  readonly calls: Map<string, number>;
  readonly change: () => void;
};

type Callback = (item: unknown, at?: number, all?: readonly unknown[]) => unknown;

const ANSWERS = 97;
const LISTED = 12;
const RARE = 5;

function keyOf(value: unknown): number {
  const text = Object.is(value, -0) ? '-0' : `${typeof value}:${String(value)}`;
  return [...text].reduce((sum, letter) => (sum * 31 + (letter.codePointAt(0) ?? 0)) % 9973, 7);
}

export function callbackFor(name: string, random: Random, rules: Rules, world: World): Callback {
  const answers = Array.from({ length: LISTED }, () => anyValue(random));
  const salt = random.below(ANSWERS);
  const loud = random.chance(0.5);
  const isSilent = rules.has('silent');
  const mayThrow = rules.breaks('silent') ? !loud : !isSilent;
  const readsPlace = rules.breaks('element-only') || !rules.has('element-only');
  return (item, at = 0, all = []) => {
    world.calls.set(name, (world.calls.get(name) ?? 0) + 1);
    if (rules.breaks('silent') && loud) {
      world.log.push([name, item]);
    }
    if (rules.breaks('quiet')) {
      world.change();
    }
    const place = readsPlace ? at * 3 + all.length : 0;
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
      world.log.push('read');
      return reads % 2 === 0 ? wanted : 'b';
    }
    if (rules.breaks('effect-free')) {
      world.change();
    }
    return wanted;
  };
}
