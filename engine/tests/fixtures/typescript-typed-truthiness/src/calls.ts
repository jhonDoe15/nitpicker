declare function assert(value: unknown, message?: string): asserts value;
declare function assertIsString(value: unknown): asserts value is string;
declare function check(...values: unknown[]): asserts values;

const FILTER = 'filter';

export function asserted(count: number, maybe: number | undefined, text: string): void {
  assert(count);
  assert(maybe, 'needs a value');
  assertIsString(count);
  check(count);
  assert(...[count]);
  assert(count && text);
}

export function predicates(values: number[], tuple: [number, string], set: Set<number>, readonly: readonly number[]): number {
  const numbers = values.filter((value) => value);
  const kept = values.some((value): number => value);
  const blocks = values.find(function (value) {
    return value;
  });
  const asyncs = values.every(async (value) => value > 0);
  const strings = tuple.filter((part) => part);
  const sets = [...set].findIndex((value) => value % 2);
  const computed = values[FILTER]((value) => value);
  const literal = values['some']((value) => value);
  const joined = values['fil' + 'ter']((value) => value);
  const templated = values[`${FILTER}`]((value) => value);
  const wrapped = values[[FILTER] as never]((value: number) => value);
  const chosen = values[readonly.length > 99 ? 'map' : 'every']((value) => value);
  const named = readonly.findLast(Boolean);
  const bits = values.filter((value) => value & 1);
  const optional = values?.filter((value) => value);
  const typed = values.filter((value): value is number => value > 0);
  return numbers.length + Number(kept) + (blocks ?? 0) + Number(asyncs) + strings.length + sets + computed.length + Number(literal) + (named ?? 0) + bits.length + optional.length + typed.length;
}

export function generics<T extends number | undefined>(values: T[]): T[] {
  return values.filter((value) => value);
}
