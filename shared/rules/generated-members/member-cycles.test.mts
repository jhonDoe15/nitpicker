import { describe, expect, it } from 'vitest';
import { cycleText, memberCycles } from './member-cycles.mts';
import type { MemberEdgeShape } from './member-cycles.mts';

function edge(link: string, line: number, many = false): MemberEdgeShape {
  const [from = '', to = ''] = link.split('>');
  return { from, to, file: 'A.java', line, field: `${from}${to}`, many };
}

function closing(edges: MemberEdgeShape[]): string[] {
  return memberCycles(edges).map(({ edge: found }) => `${found.field}:${String(found.line)}`);
}

describe('cycles between the members of classes', () => {
  it.each([
    ['a single reference back to the same class', [edge('A>A', 1)], []],
    ['a collection of the same class alone', [edge('A>A', 1, true)], []],
    ['a parent beside children of one class', [edge('A>A', 2, true), edge('A>A', 1)], ['AA:1']],
    [
      'the earliest of several parents and children',
      [edge('A>A', 4, true), edge('A>A', 3, true), edge('A>A', 9), edge('A>A', 8)],
      ['AA:8'],
    ],
    ['two classes, at the later single side', [edge('A>B', 5), edge('B>A', 2)], ['AB:5']],
    ['two classes, at the single side', [edge('A>B', 5, true), edge('B>A', 2)], ['BA:2']],
    ['two classes of collections only', [edge('A>B', 5, true), edge('B>A', 7, true)], ['BA:7']],
    [
      'two cycles that close at one field',
      [edge('A>B', 1), edge('B>A', 9), edge('B>C', 2), edge('C>A', 3), edge('A>B', 1)],
      ['CA:3', 'BA:9'],
    ],
    ['a chain that does not come back', [edge('A>B', 1), edge('B>C', 2)], []],
    [
      'a ring longer than the limit',
      ['A>B', 'B>C', 'C>D', 'D>E', 'E>F', 'F>G', 'G>A'].map((link, line) => edge(link, line)),
      [],
    ],
  ])('finds %s', (_name, edges, expected) => {
    expect(closing(edges)).toEqual(expected);
  });

  it('writes a cycle from the step after the closing one', () => {
    const steps = [
      { fromName: 'Order', field: 'lines', toName: 'Line' },
      { fromName: 'Line', field: 'order', toName: 'Order' },
    ];

    expect(cycleText(steps, steps[0])).toBe('Line.order -> Order.lines -> Line');
  });
});
