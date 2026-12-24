import { describe, expect, it } from 'vitest';
import { trailingCommas } from './kotlin-measures.mts';

const call = (argumentLines: string) => `foo(\n${argumentLines})\n`;

describe('trailingCommas', () => {
  it('does not count a wrapped condition as an argument list', () => {
    expect(trailingCommas(`if(\n    ready\n)\n${call('    a,\n').repeat(2)}`)).toBe('always');
  });

  it('does not count a list that holds only comments', () => {
    expect(trailingCommas(`${call('    // none\n')}${call('    a\n').repeat(2)}`)).toBe('never');
  });
});
