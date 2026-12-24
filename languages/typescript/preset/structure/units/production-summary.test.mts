import { describe, expect, it } from 'vitest';
import { productionAnalysis } from './production-summary.mts';

const SPAN = { start: 1, end: 2, lines: 2, source: 'a.ts' };

function unit(name: string | undefined, source = 'a.ts') {
  return { ...SPAN, source, function: name, statements: 1, maxControlNesting: 0, parameters: 0 };
}

function holder(name: string) {
  return { ...SPAN, class: name, members: 1, methods: 1 };
}

describe('the production summary', () => {
  it('orders equal units by file, then by name, with an unnamed one first', () => {
    const { rankings } = productionAnalysis({
      files: 2,
      lines: 20,
      functions: [unit('b'), unit('A', 'b.ts'), unit(undefined), unit('a')],
      classes: [holder('Second'), holder('First')],
      unparsed: [],
    });

    expect(rankings.functionLines.map((entry) => entry.function)).toEqual([
      undefined,
      'a',
      'b',
      'A',
    ]);
    expect(rankings.classLines.map((entry) => entry.class)).toEqual(['First', 'Second']);
  });
});
