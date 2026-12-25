import { compileFunction } from 'node:vm';
import { isDeepStrictEqual } from 'node:util';
import { callbackFor, valueReader, type World } from './callbacks.mts';
import { randomFrom, type Random } from './random.mts';
import type { FormCase } from './table.mts';
import {
  collectionFor,
  listFor,
  objectFor,
  type Rules,
  separatorFor,
  textFor,
  wantedFor,
} from './values.mts';

export type Broken = { readonly hole: string; readonly condition: string };

type Seen = {
  readonly outcome: unknown;
  readonly log: readonly unknown[];
  readonly source: unknown;
  readonly calls: ReadonlyMap<string, number>;
};
type Holes = Readonly<Record<string, unknown>>;

const MISSING_SHARE = 0.1;
const LIST = '$LIST';
const TEXT = '$TEXT';

function rulesOf(formCase: FormCase, hole: string, broken: Broken | undefined): Rules {
  const conditions = formCase.pair.where[hole] ?? [];
  function breaks(condition: string): boolean {
    return broken?.hole === hole && broken.condition === condition;
  }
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
  function rules(hole: string): Rules {
    return rulesOf(formCase, hole, broken);
  }
  if (Object.hasOwn(formCase.pair.where, LIST)) {
    const isMissing = formCase.form.slow.startsWith('$LIST?.') && random.chance(MISSING_SHARE);
    return isMissing ? undefined : listFor(random, rules(LIST));
  }
  if (Object.hasOwn(formCase.pair.where, TEXT)) {
    const isMissing = formCase.form.slow.startsWith('$TEXT?.') && random.chance(MISSING_SHARE);
    return isMissing ? undefined : textFor(random, rules(TEXT));
  }
  if (Object.hasOwn(formCase.pair.where, '$O')) {
    return objectFor(random, rules('$O'));
  }
  return collectionFor(random, rules(Object.hasOwn(formCase.pair.where, '$SET') ? '$SET' : '$MAP'));
}

function holesFor(
  formCase: FormCase,
  seed: number,
  broken: Broken | undefined,
): Omit<Seen, 'outcome'> & { readonly holes: Holes } {
  const random = randomFrom(seed);
  const source = sourceFor(formCase, random, broken);
  const log: unknown[] = [];
  const calls = new Map<string, number>();
  const world: World = {
    note: (entry) => {
      log.push(entry);
    },
    countCall: (name) => {
      calls.set(name, (calls.get(name) ?? 0) + 1);
    },
    change: changeOf(source),
  };
  const holes = Object.keys(formCase.pair.where).map((hole) => {
    const rules = rulesOf(formCase, hole, broken);
    if ([LIST, TEXT, '$O', '$MAP', '$SET'].includes(hole)) {
      return [hole, source] as const;
    }
    if (hole === '$S') {
      return [hole, separatorFor(random)] as const;
    }
    return hole === '$K'
      ? ([hole, valueReader(wantedFor(random, rules), rules, world)] as const)
      : ([hole, callbackFor(hole, random, rules, world)] as const);
  });
  return { holes: Object.fromEntries(holes), log, calls, source };
}

function seenOf(formCase: FormCase, text: string, seed: number, broken?: Broken): Seen {
  const { holes, log, calls, source } = holesFor(formCase, seed, broken);
  const names = Object.keys(holes).filter((name) => name !== '$X');
  const run = compileFunction(`return (${text.replaceAll('$K', '$K()')});`, names);
  const values = names.map((name) => holes[name]);
  try {
    const value: unknown = Reflect.apply(run, undefined, values);
    return { outcome: { value }, log, source, calls };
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
