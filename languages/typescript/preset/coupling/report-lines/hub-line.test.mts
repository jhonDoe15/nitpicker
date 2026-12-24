import { describe, expect, it } from 'vitest';
import { hubLine } from './hub-line.mts';

describe('coupling hub lines', () => {
  it.each([
    [0.25, '3\t1\t0.25\tsrc/hub.ts'],
    [undefined, '3\t1\tN/A\tsrc/hub.ts'],
  ])('prints instability %s', (instability, line) => {
    expect(hubLine({ source: 'src/hub.ts', fanIn: 3, fanOut: 1, instability })).toBe(line);
  });
});
