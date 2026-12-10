// A leading comment: oxlint starts the program at the first statement.
import type { Shape } from './shapes';
import { helper } from './helpers';
import type { Error } from './errors';
export * from './everything';

declare module 'ambient' {
  interface Ambient { value: string }
}
declare global {
  interface Window { extra: number }
}
namespace Legacy { export const x = 1; }
interface Local { name: string; size?: number }
enum Color { Red, Green }

export class Failure extends Error {}
export class Wrapped extends errors.HttpError {}
export class Plain { static count = 0; #hidden = 1; method(): any { return this.#hidden as unknown; } }
const Anonymous = class {};

const double = (value: number) => value * 2;
const named = function (value: unknown) { return <string>value; };
const settled = async () => { await Promise.allSettled([helper()]); };
const waiting = new Promise((resolve) => resolve(1));
const blocked = new Promise(function (resolve) { resolve(2); });

export function loops(items: readonly number[], shape: Shape) {
  for (let at = 0; at < items.length; at += 1) { console.log(items[at]); }
  for (const key in shape) { console.info(key); }
  while (items.length > 100) { break; }
  do { items = items.slice(1); } while (items.length > 3);
  items.forEach((item) => helper(item));
  expect('literal').toBe(1);
  expect.soft('text').toBe(2);
  Reflect.get(globalThis, 'x');
  window[key] = shape!;
  const __strykerValue = 'STRYKER_ACTIVE';
  const marked = `prefix activeMutant ${__strykerValue}`;
  if (items.length === 0) { return 'none'; } else { return marked; }
}

export function choose(flag: boolean, other: boolean, value: number): number {
  if (flag) return 1;
  else if (other) return value > 0xff ? (value < 2 ? 1 : 2) : 3;
  return [1, 2, 3].length + 12345678901234567890n.toString().length + /x/u.source.length;
}

export const meta = import.meta.url;
export const typed = { a: 1, b: 'two', ['computed']: true, undefined };
export const cast = value as const;
export const loose = (value as Local).name;
switch (meta) { case 'a': break; default: helper(); }
export type Pair = (string | number)[];
export type Nested = ((string));
export class Decorated { method(@inject() first?: number, @inject() /* note */ second?: string, @inject() third?: number) {} }
export function rethrow() { try { helper(); } catch (error) { throw new Error('typed import'); } }
