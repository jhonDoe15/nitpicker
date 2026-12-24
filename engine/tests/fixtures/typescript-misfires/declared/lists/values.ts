import { namesOf } from './helpers';

export type Ids = readonly string[];
export interface Listed {
  ids: string[];
}
type Hidden = Ids | undefined;
export type Wrapped = Hidden;
export const NAMES = ['a', 'b'] as const;
export const COPIED = NAMES;
export const DECLARED: Ids = load();
export const TEXT = 'a b';
export let changing = ['a'];
export { NAMES as RENAMED };
export { namesOf as textsOf } from './helpers';
export { namesOf };
export { Ids as OtherIds };
export { LOOPED } from './values';
export { NAMES as 'quoted names' };
export declare const AMBIENT;
export type Rows = Array<string>;
export type Keys = keyof Listed;

export function idsOf(rows: { id: string }[]): Ids {
  return [];
}
export function inferred(ready: boolean) {
  if (ready) {
    return ['a'];
  }
  return namesOf([]).filter(Boolean);
}
export const arrow = (rows: string[]) => rows.map((row) => row.trim());
export async function later(): Promise<string[]> {
  return [];
}
export async function laterInferred() {
  return ['a'];
}
export function text(): string {
  return 'a';
}
export function either(ready: boolean) {
  return ready ? ['a'] : 'a';
}
export function sometimes(ready: boolean) {
  if (ready) {
    return;
  }
  return ['a'];
}
export function nothing() {}
export function linesOf(output: string): string[] {
  return output.split('\n');
}
export function* steps() {
  return ['a'];
}
export function endless(): Endless {
  return endless();
}
export type Endless = Endless;
export function again() {
  return again();
}

declare function load(): Ids;
