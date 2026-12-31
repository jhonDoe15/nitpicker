import { describe, expect, it } from 'vitest';
import { RUST_PRESET_RULE_IDS, RUST_REPORT_ONLY_RULE_IDS } from '../catalog/rules/rule-ids.mts';
import { rustRuleEntries } from './rule-entries.mts';

function openingOf(id: string): string | undefined {
  return rustRuleEntries()
    .find(({ rule }) => rule === id)
    ?.summary.split(' ', 4)
    .join(' ');
}

describe('the entries of the Rust rules', () => {
  it.each([
    ['no-unused-public-item', 'Report-only. A `pub` function,'],
    ['no-io-in-loop', 'Not run by the'],
    ['no-unflushed-async-writer', 'A `tokio::fs::File`, or a'],
  ])('says how the preset treats %s', (rule, opening) => {
    expect(openingOf(rule)).toBe(opening);
  });

  it('runs every report-only rule', () => {
    expect(RUST_REPORT_ONLY_RULE_IDS).toEqual([
      'no-allocating-sort-key',
      'no-unused-public-item',
      'no-silent-error-drop',
      'no-ignored-failure-in-transaction',
      'failed-read-as-empty',
      'not-found-never-returned',
      'no-unbuffered-file-io',
      'no-http-client-per-call',
    ]);
    expect(RUST_REPORT_ONLY_RULE_IDS.filter((id) => !RUST_PRESET_RULE_IDS.includes(id))).toEqual(
      [],
    );
  });
});
