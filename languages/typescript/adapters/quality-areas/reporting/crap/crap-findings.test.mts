import { describe, expect, it } from 'vitest';
import { normalizeCrap } from './crap-findings.mts';
import type { CrapReport } from '../../typed/reporting.mts';

function identities(report: CrapReport): string[] {
  return normalizeCrap(report, 'crap', { scoreLimit: 9 })
    .filter(({ rule }) => rule === 'function-crap')
    .map(({ identity }) => identity)
    .filter((identity) => identity.endsWith(':complexity'));
}

function entry(name: string, lines?: { start?: number; end?: number }) {
  const site = { source: 'src/a.ts', function: name, complexity: 1, crap: 1 };
  return lines === undefined ? site : { ...site, lines };
}

describe('the order of CRAP sites', () => {
  it('is empty for a report without functions', () => {
    expect(identities({})).toEqual([]);
  });

  it('takes a missing start and end line as line 0, then orders by name', () => {
    const functions = [
      entry('late', { start: 3, end: 4 }),
      entry('noEnd', { start: 3 }),
      entry('second'),
      entry('first', {}),
    ];

    expect(identities({ functions })).toEqual([
      'function:first:occurrence:1:complexity',
      'function:second:occurrence:1:complexity',
      'function:noEnd:occurrence:1:complexity',
      'function:late:occurrence:1:complexity',
    ]);
  });
});
