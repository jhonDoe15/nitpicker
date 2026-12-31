import { describe, expect, it } from 'vitest';
import { mergedMutations } from './pit-tasks.mts';

function mutation(status: string, line: number, description: string): string {
  return (
    `<mutation detected="true" status="${status}"><mutatedClass>demo.A</mutatedClass>` +
    `<lineNumber>${String(line)}</lineNumber><indexes><index>1</index></indexes>` +
    `<description>${description}</description><killingTest/></mutation>`
  );
}

function report(...mutations: string[]): string {
  return `<?xml version="1.0" encoding="UTF-8"?>\n<mutations>${mutations.join('')}</mutations>`;
}

describe('mergedMutations', () => {
  it('keeps each mutant once, with the best status any test task gave it', () => {
    const merged = mergedMutations([
      report(mutation('NO_COVERAGE', 3, 'first'), mutation('KILLED', 4, 'second')),
      report(mutation('SURVIVED', 3, 'first'), mutation('SURVIVED', 4, 'second')),
    ]);

    expect(merged.match(/status="\w+"/gu)).toEqual(['status="SURVIVED"', 'status="KILLED"']);
  });

  it('keeps mutants that differ only in their description apart, escaped', () => {
    const merged = mergedMutations([
      report(mutation('KILLED', 3, 'a &lt; b'), mutation('KILLED', 3, 'a &amp; b')),
    ]);

    expect(merged).toContain('<description>a &lt; b</description>');
    expect(merged).toContain('<description>a &amp; b</description>');
    expect(merged).toContain('<indexes><index>1</index></indexes>');
  });
});
