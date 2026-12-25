import { beforeAll, describe, expect, it } from 'vitest';
import { type ProjectFacts, byId, factsOfFiles } from '../../test-support/project.mts';

const FILES = {
  'src/decide.ts': `
export enum Color { Red, Green, 'dark blue' = 'b' }
export namespace shades { export enum Shade { Light, Dark } }
export interface Point { kind: string; x: number; flag: boolean }
export class Holder { constructor(public mode: string) {} point!: Point; run(): number {
  if (this.point.kind === 'a') return 1;
  return 0;
} }
declare function make(): Point;
export function keywords(p: Point) {
  if (p.flag === false || p.flag === null || p.flag === true) return 1;
  if (p.x === -1) return 2;
  if (p.x === +1) return 2;
  if (p.kind === undefined) return 3;
  return 4;
}
export interface Wrap { point: Point }
export function through(wrap: Wrap) { if (wrap.point.kind === 'a') return 1; return 0; }
export function nested(color: shades.Shade) {
  if (color === shades.Shade.Light || color === shades.Shade.Dark) return 1; return 0; }
export function colors(color: Color) { switch (color) { case Color.Red: return 1; case Color.Green: } return 0; }
export function calls(p: Point, list: string[], other: string) {
  if (list.indexOf('a')) return 1;
  if (make().kind === 'a') return 2;
  if (p['kind'] === 'a') return 3;
  if ('a' === p.kind) return 4;
  if (['a', other].includes(p.kind)) return 5;
  if ([].includes(p.kind as never)) return 6;
  if (['a'].includes()) return 7;
  if (make()) return 8;
  if (list[0] === 'a') return 9;
  if (list[list.length] === 'a') return 10;
  if (p.x === !1) return 11;
  if (other === other) return 12;
  return 0;
}
export function unknownOwner(value: any) { if (value.kind === 'a') return 1; return 0; }
export function methods(value: { kind(): string }) { if (value.kind === 'a') return 1; return 0; }
export function refuses(color: Color) { switch (color) { case Color.Red: throw new Error(); case Color.Green: } }
export function stops(color: Color) { switch (color) { case Color.Red: return; case Color.Green: } }
export function works(color: Color) { switch (color) { case Color.Red: make(); return true; case Color.Green: } }
export function acts(color: Color) { switch (color) { case Color.Red: make(); case Color.Green: } }
export function rejects(color: Color) { switch (color) { case Color.Red: unreachable(color); case Color.Green: } }
`,
  'src/expando.js': `
export class Expando {
  constructor() { this.set = 'a'; /** @type {string} */ this.bare; }
  decide() { if (this.set === 'a') return 1; if (this.bare === 'a') return 2; return 0; }
}
`,
};

let facts: ProjectFacts;

beforeAll(() => {
  facts = factsOfFiles(FILES);
});

const KIND = 'src/decide.ts#Point.kind';

describe('decisions on unusual subjects and constants', () => {
  it.each([
    ['src/decide.ts#Holder.run', [{ subject: KIND, groups: [['a']], line: 6 }]],
    [
      'src/decide.ts#keywords',
      [
        { subject: 'src/decide.ts#Point.flag', groups: [['false', 'null', 'true']], line: 11 },
        { subject: 'src/decide.ts#Point.x', groups: [['-1']], line: 12 },
        { subject: KIND, groups: [['undefined']], line: 14 },
      ],
    ],
    [
      'src/decide.ts#nested',
      [{ subject: 'src/decide.ts#shades.Shade', groups: [['Light', 'Dark']], line: 20 }],
    ],
    [
      'src/decide.ts#colors',
      [{ subject: 'src/decide.ts#Color', groups: [['Red'], ['Green']], line: 21, selects: true }],
    ],
    [
      'src/decide.ts#calls',
      [
        { subject: KIND, groups: [['a']], line: 24 },
        { subject: KIND, groups: [['a']], line: 25 },
        { subject: KIND, groups: [['a']], line: 26 },
      ],
    ],
    ['src/decide.ts#unknownOwner', undefined],
    ['src/decide.ts#methods', undefined],
    [
      'src/decide.ts#works',
      [{ subject: 'src/decide.ts#Color', groups: [['Red'], ['Green']], line: 41, selects: true }],
    ],
    [
      'src/decide.ts#refuses',
      [{ subject: 'src/decide.ts#Color', groups: [['Red'], ['Green']], line: 39 }],
    ],
    [
      'src/decide.ts#stops',
      [{ subject: 'src/decide.ts#Color', groups: [['Red'], ['Green']], line: 40, selects: true }],
    ],
    [
      'src/decide.ts#acts',
      [{ subject: 'src/decide.ts#Color', groups: [['Red'], ['Green']], line: 42, selects: true }],
    ],
    [
      'src/decide.ts#rejects',
      [{ subject: 'src/decide.ts#Color', groups: [['Red'], ['Green']], line: 43 }],
    ],
    [
      'src/expando.js#Expando.decide',
      [{ subject: 'src/expando.js#Expando.set', groups: [['a']], line: 4 }],
    ],
  ])('lists the decisions of %s', (id, decisions) => {
    expect(byId(facts.callables, id).decisions).toEqual(decisions);
  });
});
