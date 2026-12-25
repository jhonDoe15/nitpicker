import { describe, expect, it } from 'vitest';
import type { FindingRow } from '../../rust-types.mts';
import { asksForCertain, certainPlaces } from './certain-results.mts';

function mark(rule: string, column?: number, tool = 'rust-rules'): FindingRow {
  return {
    tool,
    rule,
    path: 'src/lib.rs',
    identity: rule,
    message: rule,
    classification: 'enforceable',
    ...(column === undefined ? {} : { location: { line: 3, column } }),
  };
}

const PLACES = certainPlaces([
  mark('_CertainResult', 5),
  mark('_CertainResult-in-tests', 7),
  mark('no-unchecked-byte-slice', 9),
  mark('_CertainResult', 11, 'custom'),
  mark('_CertainResult'),
]);

describe('asksForCertain', () => {
  it.each([
    ['expect_used', 5, true],
    ['unwrap_used', 5, true],
    ['let_underscore_must_use', 7, true],
    ['needless_clone', 5, false],
    ['expect_used', 6, false],
    ['expect_used', 9, false],
    ['expect_used', 11, false],
  ])('answers for %s at column %i', (rule, column, asks) => {
    const diagnostic = {
      tool: 'clippy',
      rule,
      file: 'src/lib.rs',
      line: 3,
      column,
      message: rule,
      error: false,
    };

    expect(asksForCertain(diagnostic, PLACES)).toBe(asks);
  });
});
