import { describe, expect, it } from 'vitest';
import { entriesOf } from './knip-report.mts';

describe('the entries of a knip report', () => {
  it('are none for a report without issues', () => {
    expect(entriesOf({})).toEqual([]);
  });
});
