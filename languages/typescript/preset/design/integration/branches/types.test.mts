import { beforeAll, describe, expect, it } from 'vitest';
import { type ProjectFacts, byId, factsOfFiles } from '../../test-support/project.mts';

const FILES = {
  'src/shapes.ts': `
export interface Merged { a: number }
export interface Merged { b: number }
export default class {}
export type Flags = true | false;
export type Grouped = ('a') | \`b\` | -1 | 2;
export type Looped = Again;
export type Again = Looped;
export namespace ns { export type Inner = 'x' }
export type Outer = ns.Inner;
export type Unknown = Missing;
export enum Spaced { 'a b' = 1, c }
export interface Loose extends Record<'key', string> {}
export class Held {
  list = [1] as const;
  other = [2] as number[];
  later;
  plain = 1;
  keep: number[] = [];
  constructor() {
  this.later = [];
  this.plain += 1;
  } }
export class Overloaded { constructor(); constructor(a?: number) {} }
export class Marked { /** @deprecated */ a = 1; }
export const frozen = [1] as const;
export const cast = [1] as number[];
export const [one, , two] = [1, 2, 3];
export const { nested: { deep } } = { nested: { deep: [] } };
export let changed = []; changed = [];
`,
  'src/receivers.ts': `
import * as shapes from './shapes';
export function pick(value: (shapes.Merged | undefined), color: shapes.Spaced) {
  const red = shapes.Spaced.c;
  return value;
}
export function ofMember(c = shapes.Spaced.c, d = JSON.parse('1'), e: (shapes.Merged) | null = null) { return c; }
export function member(c: shapes.Spaced.c) { return c; }
export function refusing() { throw new Error; }
export function rethrows(error: Error) { throw error; }
export function refusesToday() { throw new Error(\`not yet supported\`); }
`,
  'src/wrapper.tsx': `
declare function memo<T>(value: T): T;
export const Wrapped = memo(() => null);
export const Alias = memo(Wrapped);
export default memo(() => null);
`,
  'src/arrow.ts': `
export default () => 1;
export const self = () => this;
declare const value: { a: number };
let a = 0;
let fallback = 1;
export function assigns() { ({ a = fallback } = value); this.a++; --a; }
`,
};

let facts: ProjectFacts;

beforeAll(() => {
  facts = factsOfFiles(FILES);
});

function fields(id: string) {
  return byId(facts.types, id).fields;
}

describe('types declared in unusual ways', () => {
  it('lists literal aliases, namespaced aliases and quoted enum members as enums', () => {
    expect(
      facts.types.filter(({ kind }) => kind === 'enum').map(({ id, cases }) => [id, cases]),
    ).toEqual([
      ['src/shapes.ts#Grouped', ['a', 'b', '-1', '2']],
      ['src/shapes.ts#ns.Inner', ['x']],
      ['src/shapes.ts#Outer', ['x']],
      ['src/shapes.ts#Spaced', ['a b', 'c']],
    ]);
  });

  it('merges repeated interfaces and names an anonymous class default', () => {
    expect([
      fields('src/shapes.ts#Merged'),
      byId(facts.types, 'src/shapes.ts#default').name,
    ]).toEqual([[{ name: 'a' }, { name: 'b' }], 'default']);
  });

  it('calls a class adorned for a deprecated member, not for an overloaded constructor', () => {
    expect(
      ['Marked', 'Overloaded'].map((name) => byId(facts.types, `src/shapes.ts#${name}`).adorned),
    ).toEqual([true, undefined]);
  });

  it('leaves out fields that no project declaration backs', () => {
    expect(fields('src/shapes.ts#Loose')).toBeUndefined();
  });

  it('marks the class fields whose values can be mutated', () => {
    expect(fields('src/shapes.ts#Held')).toEqual([
      { name: 'list' },
      { name: 'other', mutable: true },
      { name: 'later', mutable: true },
      { name: 'plain' },
      { name: 'keep', mutable: true },
    ]);
  });

  it('lists destructured module constants and marks reassigned variables immutable', () => {
    expect(fields('src/shapes.ts')).toEqual([
      { name: 'frozen' },
      { name: 'cast', mutable: true },
      { name: 'one', mutable: true, private: true },
      { name: 'two', mutable: true, private: true },
      { name: 'deep', mutable: true, private: true },
      { name: 'changed' },
    ]);
  });

  it('types parameters from qualified, nullable and enum member annotations', () => {
    expect(
      ['pick', 'ofMember'].map((name) => byId(facts.callables, `src/receivers.ts#${name}`).params),
    ).toEqual([
      [
        { name: 'value', type: 'src/shapes.ts#Merged' },
        { name: 'color', type: 'src/shapes.ts#Spaced' },
      ],
      [
        { name: 'c', type: 'src/shapes.ts#Spaced', optional: true },
        { name: 'd', optional: true },
        { name: 'e', type: 'src/shapes.ts#Merged', optional: true },
      ],
    ]);
  });

  it.each([
    ['refusing', undefined],
    ['rethrows', undefined],
    ['refusesToday', true],
  ])('tells whether %s only refuses to run', (name, refuses) => {
    expect(byId(facts.callables, `src/receivers.ts#${name}`).refuses).toBe(refuses);
  });

  it('finds the callables behind component wrappers', () => {
    const ids = facts.callables.map(({ id }) => id).filter((id) => id.startsWith('src/wrapper'));

    expect(ids).toEqual([
      'src/wrapper.tsx#Wrapped',
      'src/wrapper.tsx#default',
      'src/wrapper.tsx#memo@1',
      'src/wrapper.tsx#memo@2',
    ]);
  });
});
