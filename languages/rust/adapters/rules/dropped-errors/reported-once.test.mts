import { describe, expect, it } from 'vitest';
import { droppedErrorsOnce } from './reported-once.mts';
import type { FindingRow } from '../../rust-types.mts';

function row(tool: string, rule: string, line?: number): FindingRow {
  return {
    tool,
    rule,
    path: 'src/lib.rs',
    identity: `${rule}:${String(line)}`,
    message: rule,
    classification: 'descriptive',
    ...(line === undefined ? {} : { location: { line } }),
  };
}

describe('a dropped error that clippy and the engine both see', () => {
  const lint = (line: number) => row('clippy', 'let_underscore_must_use', line);
  const reported = row('rust-rules', 'no-silent-error-drop', 2);
  const quiet = row('rust-rules', '_QuietErrorDrop', 3);
  const other = row('rust-rules', 'no-unchecked-byte-slice', 4);
  const unplaced = row('clippy', 'unused_must_use');

  it('is reported once, and not at all where nothing is lost', () => {
    const built = [lint(2), lint(3), lint(4), unplaced];

    const certain = ['_CertainResult', '_CertainResult-in-tests'].map((rule) =>
      row('rust-rules', rule, 4),
    );

    expect(droppedErrorsOnce(built, [reported, quiet, ...certain, other])).toEqual([
      lint(4),
      unplaced,
      reported,
      other,
    ]);
  });
});
