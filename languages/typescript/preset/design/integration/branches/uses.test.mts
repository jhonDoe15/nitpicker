import { beforeAll, describe, expect, it } from 'vitest';
import { type ProjectFacts, byId, factsOfFiles } from '../../test-support/project.mts';

const FILES = {
  'src/uses.ts': `
export interface Point { x: number; y: number; flag: boolean; move(): void }
export class Holder {
  a = 1;
  b = 2;
  total = () => this.a;
  point!: Point;
  shared() { const { a, b: renamed } = this; return a + renamed; }
  bare() { if (this.a) return; return this['b']; }
  other(rest: { a: number }) { const { a } = rest; return a; }
  nested() { [1].map(function (this: Holder) { const { a } = this; return a; }); }
  loop() { for (; this.point.flag; ) {} while (this.point['flag']) {} return this.point.x; }
}
export interface Outer { point: Point }
export function through(outer: Outer) { return outer.point.x; }
export function sink(point: Point) { return point.x; }
export function take([first]: Point[] & Point) { return first; }
export function tuple([first]: Point) { return first; }
export function wrapped(point: Point) { return (point!).x + sink((point)); }
export function patterns(point: Point) { const { 'x': one, ...more } = point; return one; }
export function computed(point: Point, key: 'x') { const { [key]: one } = point; return one; }
export function numbers(point: Point) { const { 1: one } = point as never; return one; }
declare function make(): Point;
declare const global: Point;
export function reads(points: Point) {
  const local: Point = make();
  for (; local.flag; ) {}
  if (global.x) return make().x;
  if (points['move']) return 1;
  if (points['flag']) return 2;
  return local['x'];
}
export class Empty { constructor() { return; } value() { return; } }
`,
};

let facts: ProjectFacts;

beforeAll(() => {
  facts = factsOfFiles(FILES);
});

const POINT = 'src/uses.ts#Point';

function callable(name: string) {
  return byId(facts.callables, `src/uses.ts#${name}`);
}

describe('field reads and parameter uses at unusual sites', () => {
  it.each([
    ['Holder.shared', ['a', 'b'], undefined],
    ['Holder.bare', ['a', 'b'], 'b'],
    ['Holder.nested', undefined, undefined],
    ['Empty.value', undefined, undefined],
  ])('lists the own fields of %s', (name, ownFields, returnsField) => {
    const { ownFields: own, returnsField: returned } = callable(name);

    expect([own, returned]).toEqual([ownFields, returnsField]);
  });

  it.each([
    ['Holder.loop', [{ type: POINT, fields: ['flag', 'x'], line: 12, decided: ['flag'] }]],
    [
      'reads',
      [
        { type: POINT, fields: ['flag', 'x'], line: 27, decided: ['flag'] },
        { type: POINT, fields: ['flag'], line: 30, decided: ['flag'] },
      ],
    ],
  ])('lists the values read by %s', (name, reads) => {
    expect(callable(name).reads).toEqual(reads);
  });

  it.each([
    ['tuple', [], [], false],
    ['wrapped', ['x'], [{ target: 'src/uses.ts#sink', position: 0 }], false],
    ['patterns', ['x'], [], true],
    ['computed', [], [], true],
    ['numbers', ['1'], [], false],
  ])('records how %s uses its parameter', (name, fields, forwards, opaque) => {
    expect(callable(name).paramUses).toEqual([
      { param: 0, fields, forwards, ...(opaque ? { opaque } : {}) },
    ]);
  });
});
