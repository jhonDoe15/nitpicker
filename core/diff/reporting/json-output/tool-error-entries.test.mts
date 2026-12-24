import { describe, expect, it } from 'vitest';
import { fieldOf, parseJson } from '../../../../shared/values/readers.mts';
import { snapshotJson } from './json-output.mts';

describe('the tool errors of the JSON output', () => {
  it('head an error with its first line, or say that the tool gave none', () => {
    const json = snapshotJson({
      report: {
        summary: {},
        findings: [],
        toolErrors: [
          { tool: 'fix', rule: 'fix-failed', message: 'first line\nsecond line' },
          { tool: 'lint', message: '' },
        ],
      },
      outputRoot: import.meta.dirname,
      exitCode: 2,
    });

    expect(fieldOf(parseJson(json), 'toolErrors')).toEqual([
      { tool: 'fix', rule: 'fix-failed', headline: 'first line' },
      { tool: 'lint', headline: 'lint failed with no message' },
    ]);
  });
});
