import { compileFunction } from 'node:vm';
import { isDeepStrictEqual } from 'node:util';
import { callbackFor, valueReader, type World } from './callbacks.mts';
import { randomFrom, type Random } from './random.mts';
import type { FormCase } from './table.mts';
import { collectionFor, listFor, objectFor, type Rules, wantedFor } from './values.mts';

export type Broken = { readonly hole: string; readonly condition: string };

type Seen = {
  readonly outcome: unknown;
  readonly log: readonly unknown[];
  readonly source: unknown;
  readonly calls: ReadonlyMap<string, number>;
};
type Holes = Readonly<Record<string, unknown>>;

const MISSING_SHARE = 0.1;

function rulesOf(formCase: FormCase, hole: string, broken: Broken | undefined): Rules {
  const conditions = formCase.pair.where[hole] ?? [];
  const breaks = (condition: string) => broken?.hole === hole && broken.condition === condition;
  return { breaks, has: (condition) => conditions.includes(condition) && !breaks(condition) };
}

function changeOf(source: unknown): () => void {
  return () => {
    if (Array.isArray(source)) {
      source.push('changed');
      source[0] = 'changed';
    } else if (source instanceof Set || source instanceof Map) {
      source.clear();
    } else if (typeof source === 'object' && source !== null) {
      for (const key of Object.keys(source)) {
        Reflect.deleteProperty(source, key);
      }
    }
  };
}

function sourceFor(formCase: FormCase, random: Random, broken: Broken | undefined): unknown {
  const rules = (hole: string) => rulesOf(formCase, hole, broken);
  if ('$LIST' in formCase.pair.where) {
    const isMissing = formCase.form.slow.startsWith('$LIST?.') && random.chance(MISSING_SHARE);
    return isMissing ? undefined : listFor(random, rules('$LIST'));
  }
  if ('$O' in formCase.pair.where) {
    return objectFor(random, rules('$O'));
  }
  return collectionFor(random, rules('$SET' in formCase.pair.where ? '$SET' : '$MAP'));
}

function holesFor(
  formCase: FormCase,
  seed: number,
  broken: Broken | undefined,
): { readonly holes: Holes; readonly world: World; readonly source: unknown } {
  const random = randomFrom(seed);
  const source = sourceFor(formCase, random, broken);
  const world: World = { log: [], calls: new Map(), change: changeOf(source) };
  const holes = Object.keys(formCase.pair.where).map((hole) => {
    const rules = rulesOf(formCase, hole, broken);
    if (['$LIST', '$O', '$MAP', '$SET'].includes(hole)) {
      return [hole, source] as const;
    }
    return hole === '$K'
      ? ([hole, valueReader(wantedFor(random, rules), rules, world)] as const)
      : ([hole, callbackFor(hole, random, rules, world)] as const);
  });
  return { holes: Object.fromEntries(holes), world, source };
}

function compiled(form: string, names: readonly string[]): (...holes: unknown[]) => unknown {
  const code = form.replaceAll('$K', '$K()');
  return compileFunction(`return (${code});`, [...names]) as (...holes: unknown[]) => unknown;
}

function seenOf(formCase: FormCase, text: string, seed: number, broken?: Broken): Seen {
  const { holes, world, source } = holesFor(formCase, seed, broken);
  const names = Object.keys(holes).filter((name) => name !== '$X');
  const run = compiled(text, names);
  const values = names.map((name) => holes[name]);
  const { log, calls } = world;
  try {
    return { outcome: { value: run(...values) }, log, source, calls };
  } catch (error) {
    return { outcome: { thrown: String(error) }, log, source, calls };
  }
}

export type Comparison = { readonly same: boolean; readonly extraCalls: boolean };

export function compareForms(formCase: FormCase, seed: number, broken?: Broken): Comparison {
  const slow = seenOf(formCase, formCase.form.slow, seed, broken);
  const fast = seenOf(formCase, formCase.form.fast, seed, broken);
  const same =
    isDeepStrictEqual(slow.outcome, fast.outcome) &&
    isDeepStrictEqual(slow.log, fast.log) &&
    isDeepStrictEqual(slow.source, fast.source);
  const extraCalls = [...fast.calls].some(([name, count]) => count > (slow.calls.get(name) ?? 0));
  return { same, extraCalls };
}
