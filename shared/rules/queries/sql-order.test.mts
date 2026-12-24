import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { fieldOf, listOf, textOf, textsOf } from '../../values/readers.mts';
import { DYNAMIC } from '../security/sql-text.mts';
import { sqlOrderGaps } from './sql-order.mts';

function readCases(): { reports: [string, string[]][]; allows: [string][] } {
  try {
    const cases: unknown = JSON.parse(
      readFileSync(new URL('test-support/sql-order-cases.json', import.meta.url), 'utf8'),
    );
    return {
      reports: listOf(fieldOf(cases, 'reports')).map((row) => [
        textOf(listOf(row)[0]),
        textsOf(listOf(row)[1]),
      ]),
      allows: listOf(fieldOf(cases, 'allows')).map((row) => [textOf(listOf(row)[0])]),
    };
  } catch (error) {
    throw new Error('Cannot read the SQL order cases', { cause: error });
  }
}

const CASES = readCases();
const kinds = (text: string): string[] =>
  sqlOrderGaps(text).map(({ kind, form }) => `${kind}:${form}`);

describe('sqlOrderGaps', () => {
  it.each(CASES.reports)('reports %j', (text, expected) => {
    expect(kinds(text)).toEqual(expected);
  });

  it.each(CASES.allows)('allows %j', (text) => {
    expect(sqlOrderGaps(text)).toEqual([]);
  });
});

describe('a selection the rule cannot split', () => {
  it('reports a page over a selection with no space after `select`', () => {
    expect(kinds('select(a) from t limit 1')).toEqual(['page:LIMIT 1']);
  });
});

describe('a part of a statement the rule cannot read', () => {
  it('silences the whole page when it is no select of its own', () => {
    expect(kinds(`select a from t where (b ${DYNAMIC}) limit 5`)).toEqual([]);
  });

  it('leaves the page alone when it is a select of its own', () => {
    expect(kinds(`select a from t where x in (select ${DYNAMIC} ${DYNAMIC}) limit 5`)).toEqual([
      'page:LIMIT 5',
    ]);
  });
});
