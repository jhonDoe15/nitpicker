import { describe, expect, it } from 'vitest';
import { deadGroups } from './class-groups.mts';

function usersOf(uses: Readonly<Record<string, readonly string[]>>) {
  return new Map(Object.entries(uses).map(([key, users]) => [key, new Set(users)]));
}

describe('groups of classes that nothing outside uses', () => {
  it('holds a class without users alone and a ring together', () => {
    const users = usersOf({ B: ['C'], C: ['B'], D: ['A'] });

    expect(deadGroups(['A', 'B', 'C', 'D'], users)).toEqual([['A'], ['B', 'C']]);
  });

  it('leaves out a ring that a class outside it uses', () => {
    const users = usersOf({ B: ['C', 'App'], C: ['B'] });

    expect(deadGroups(['B', 'C'], users)).toEqual([]);
  });

  it('leaves out a ring that only another ring uses', () => {
    const users = usersOf({ A: ['B'], B: ['A'], C: ['D', 'A'], D: ['C'] });

    expect(deadGroups(['A', 'B', 'C', 'D'], users)).toEqual([['A', 'B']]);
  });

  it('leaves out a ring with a class that may not be reported', () => {
    expect(deadGroups(['B'], usersOf({ B: ['C'], C: ['B'] }))).toEqual([]);
  });

  it('ends at once on a long chain and on a dense group', () => {
    const names = Array.from({ length: 400 }, (_, index) => `C${String(index)}`);
    const chain = usersOf(
      Object.fromEntries(names.slice(1).map((name, index) => [name, [`C${String(index)}`]])),
    );
    const dense = usersOf(
      Object.fromEntries(names.map((name) => [name, names.filter((other) => other !== name)])),
    );
    const started = performance.now();

    expect(deadGroups(names, chain)).toEqual([['C0']]);
    expect(deadGroups(names, dense)[0]).toHaveLength(400);
    expect(performance.now() - started).toBeLessThan(1000);
  });
});
