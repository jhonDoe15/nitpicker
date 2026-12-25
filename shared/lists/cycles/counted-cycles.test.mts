import { expect, it } from 'vitest';
import { reachable, reachesLimit, withoutCycles } from './counted-cycles.mts';

const edge = (source: string, target: string) => ({ source, target });
const start = { node: 'a', counter: 'depth' };

it('reaches a node through others, and itself', () => {
  expect(reachable('a', [edge('a', 'b'), edge('b', 'c'), edge('d', 'a')])).toEqual(
    new Set(['a', 'b', 'c']),
  );
});

it('leaves out whole cycles only', () => {
  const walk = [edge('a', 'b'), edge('b', 'a')];
  const own = edge('c', 'c');
  const outside = edge('b', 'c');
  const sizes: number[] = [];

  const kept = withoutCycles([...walk, outside, own], (cycle) => {
    sizes.push(cycle.length);
    return cycle.length > 1;
  });

  expect({ kept, sizes }).toEqual({ kept: [outside, own], sizes: [2, 1] });
});

it.each([
  { name: 'a step with a stop', step: 1, isStopped: true, expected: true },
  { name: 'a counter that stands still', step: 0, isStopped: true, expected: false },
  { name: 'a step nobody stops', step: 1, isStopped: false, expected: false },
])('says $expected for $name', ({ step, isStopped, expected }) => {
  expect(
    reachesLimit([edge('a', 'a')], start, (_, counter) => ({ counter, step, isStopped })),
  ).toBe(expected);
});

it('needs no stop on a way that does not come back', () => {
  expect(
    reachesLimit([edge('a', 'b')], start, (_, counter) => ({ counter, step: 0, isStopped: false })),
  ).toBe(true);
});

it('needs the count on every way round', () => {
  const cycle = [edge('a', 'b'), edge('b', 'a')];

  expect(
    reachesLimit(cycle, start, ({ source }, counter) =>
      source === 'a' ? { counter, step: 1, isStopped: true } : undefined,
    ),
  ).toBe(false);
});

it('takes one counter for each member', () => {
  const cycle = [edge('a', 'b'), edge('b', 'a')];
  const handOn = (back: string) => (each: { source: string }) => ({
    counter: each.source === 'a' ? 'level' : back,
    step: 1,
    isStopped: true,
  });

  expect([
    reachesLimit(cycle, start, handOn('depth')),
    reachesLimit(cycle, start, handOn('other')),
  ]).toEqual([true, false]);
});
