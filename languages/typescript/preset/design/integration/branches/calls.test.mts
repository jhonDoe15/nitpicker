import { beforeAll, describe, expect, it } from 'vitest';
import { placesOf } from '../../../../../../shared/rules/design/test-support/places.mts';
import { type ProjectFacts, byId, factsOfFiles } from '../../test-support/project.mts';

const FILES = {
  'src/calls.ts': `
export function helper(): number { return 1; }
export function takes(callback: () => number): number { return callback(); }
export class Held {
  run(): void { helper(); takes((helper)); }
  get value(): number { return 1; }
  read(): number { return this.value! + (this.value); }
  nested(): void { [1].map(function (this: Held) { this.run(); }); }
  build(): void { new Held(); }
}
export function open(): Resource { return new Resource(); }
export class Resource {
  plain = 1;
  [Symbol.dispose](): void {}
}
export function duplicate(): void { function held() {} using held = open(); }
export async function closes(): Promise<void> {
  await using first = open();
  using second = { plain: 1 };
}
export function unbound(): void { using {plain} = open(); }
export class Thing { constructor() {} go(): void {} part = () => null; }
export const shared = new Thing();
export class Maker {
  make(): Thing { return new Thing(); }
  use(box: { thing: Thing }): void { const { thing } = box; thing.go(); shared.go(); }
}
`,
  'src/forward.ts': `
import { shared, takes } from './calls';
export class Remote { use(): void { shared.go(); } }
declare const outer: () => number;
export function wrap(callback: () => number): number { return (takes(callback)); }
export function other(): number { return takes(outer); }
export function element(callbacks: (() => number)[]): number { return takes(callbacks[0]!); }
export function spread(...callback: (() => number)[]): number { return takes(callback); }
export function optional(callback: () => number): number | undefined { return takes?.(callback); }
export async function promised(callback: () => number): Promise<number> { return takes(callback); }
export function* generated(callback: () => number) { takes(callback); }
`,
  'src/view.tsx': `
export function Badge() { return null; }
export class Part { show = () => null; render() { return <this.show />; } }
export class View { render() { return <Badge />; } }
`,
  'src/script.ts': `
const SCRIPT = [helperOne];
const { first } = { first: helperOne };
function helperOne(): void {}
export function shadow(SCRIPT: number) { return SCRIPT; }
export function tagged(strings: TemplateStringsArray): string { return strings[0]!; }
export function use() { tagged\`x\`; return { helperOne }; }
import './calls';
export { gone } from './nowhere';
import { missing } from './nowhere';
export function usesMissing() { missing(); }
export default () => 1;
`,
  'src/other.ts': `
import run from './script';
export function caller() { run(); }
export class NoBase { constructor() { super(); } }
export function loose() { super(); }
export function factory() { return (callback: () => void) => callback(); }
factory()(() => 1);
export default function () {}
export default 5;
export function same() {}
export const same = () => 1;
namespace Area { export function f() {} }
namespace Area { export function f() {} }
export const { a } = { a: 1 };
`,
};

let facts: ProjectFacts;

beforeAll(() => {
  facts = factsOfFiles(FILES);
});

describe('calls, forwards and references at unusual sites', () => {
  it.each([
    [
      'src/calls.ts#Held.run',
      [
        { target: 'src/calls.ts#helper', line: 5 },
        { target: 'src/calls.ts#takes', line: 5 },
      ],
    ],
    [
      'src/calls.ts#Held.read',
      [
        { target: 'src/calls.ts#Held.value', line: 7, receiver: 'this' },
        { target: 'src/calls.ts#Held.value', line: 7, receiver: 'this' },
      ],
    ],
    ['src/calls.ts#Held.nested', [{ target: 'src/calls.ts#Held.run', line: 8 }]],
    ['src/calls.ts#Held.build', undefined],
    ['src/calls.ts#duplicate', [{ target: 'src/calls.ts#open', line: 16 }]],
    ['src/view.tsx#View.render', [{ target: 'src/view.tsx#Badge', line: 4 }]],
    ['src/other.ts#caller', [{ target: 'src/script.ts#default', line: 3 }]],
    ['src/other.ts#NoBase.constructor', undefined],
    ['src/other.ts#loose', undefined],
    ['src/script.ts#usesMissing', undefined],
  ])('lists the calls of %s', (id, calls) => {
    expect(byId(facts.callables, id).calls).toEqual(calls);
  });

  it('gives no receiver to a call on an imported instance', () => {
    expect(byId(facts.callables, 'src/forward.ts#Remote.use').calls).toEqual([
      { target: 'src/calls.ts#Thing.go', line: 3 },
    ]);
  });

  it('records a forward through parentheses', () => {
    expect(byId(facts.callables, 'src/forward.ts#wrap').forward).toEqual({
      target: 'src/calls.ts#takes',
      arguments: [0],
      returned: true,
    });
  });

  it.each(['other', 'element', 'spread', 'optional', 'promised', 'generated'])(
    'records no forward for %s',
    (name) => {
      expect(byId(facts.callables, `src/forward.ts#${name}`).forward).toBeUndefined();
    },
  );

  it.each([
    ['src/calls.ts#Held.run', ['src/calls.ts#helper']],
    ['src/script.ts#use', ['src/script.ts#helperOne']],
    ['src/script.ts#shadow', undefined],
  ])('lists the values referenced by %s', (id, references) => {
    expect(byId(facts.callables, id).references).toEqual(references);
  });

  it('numbers callables that share a name and names unnamed ones default', () => {
    const ids = facts.callables.map(({ id }) => id).filter((id) => id.startsWith('src/other.ts'));

    expect(ids).toEqual([
      'src/other.ts#caller',
      'src/other.ts#NoBase.constructor',
      'src/other.ts#loose',
      'src/other.ts#factory',
      'src/other.ts#default',
      'src/other.ts#same',
      'src/other.ts#same~2',
      'src/other.ts#Area.f',
      'src/other.ts#Area.f~2',
      'src/other.ts#callback@1',
    ]);
  });

  it.each([
    ['src/view.tsx#Part.render', [{ target: 'src/view.tsx#Part.show', line: 3 }]],
    ['src/calls.ts#Maker.make', [{ target: 'src/calls.ts#Thing.constructor', line: 25 }]],
  ])('gives no receiver to the construction or element in %s', (id, calls) => {
    expect(byId(facts.callables, id).calls).toEqual(calls);
  });

  it('places a call that is a whole statement in the list it runs in', () => {
    const steps = factsOfFiles({
      'src/job.ts': `
export class Job { open(): void {} async send(): Promise<void> {} close(): void {} }
export async function run(job: Job, mode: number): Promise<void> {
  job.open();
  try {
    await job.send();
    try { job.send(); } finally { job.close(); }
  } catch { job.close(); } finally { job.close(); }
  switch (mode) { case 1: job.open(); job.close(); break; default: job.open(); }
  void job.open();; (await job.send());
  try { job.open(); } catch { mode; }
  if (mode > 2) job.close();
  return job.send();
}
`,
    });

    expect(placesOf(byId(steps.callables, 'src/job.ts#run').calls ?? [])).toEqual([
      'open 0:0',
      'send 0:1',
      'send 0:2',
      'close 0:3',
      'close 1:0',
      'close 0:4',
      'open 2:0',
      'close 2:1',
      'open 3:0',
      'open 0:6',
      'send 0:7',
      'open 0:8',
      'close',
      'send',
    ]);
  });
});
