import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryRootMaker } from '../../core/test-support/temporary-roots.mts';
import { recordEslintReports } from '../record-eslint-reports.mts';

const temporaryRoot = temporaryRootMaker('record-eslint-');

const records = [
  { policyConfig: 'b', files: ['x'], policySha: '1' },
  { policyConfig: 'a', files: ['x'], policySha: '2' },
  { policyConfig: 'a', files: ['x'], policySha: '2' },
];

function recording(statuses: { readonly tests: number; readonly format: number }) {
  const output = path.join(temporaryRoot(), 'reports.json');
  const run = (
    _command: string,
    args: readonly string[],
    options: { readonly env?: NodeJS.ProcessEnv | undefined },
  ) => {
    if (args.includes('--write')) {
      return { status: statuses.format };
    }
    const directory = options.env?.['NITPICKER_DIFF_RECORD_DIR'] ?? '';
    for (const [index, record] of records.entries()) {
      writeFileSync(path.join(directory, `${String(index)}.json`), JSON.stringify(record));
    }
    return { status: statuses.tests };
  };
  return { output, run };
}

describe('recording the eslint reports', () => {
  it('writes each snapshot once, ordered by policy', () => {
    const { output, run } = recording({ tests: 0, format: 0 });

    const anyVersions: unknown = expect.any(Object);

    expect(recordEslintReports({}, { run, output })).toBe(2);
    expect(JSON.parse(readFileSync(output, 'utf8'))).toEqual({
      versions: anyVersions,
      snapshots: [records[1], records[0]],
    });
  });

  it.each([
    [{ tests: 1, format: 0 }, 'recording run failed with exit status 1'],
    [{ tests: 0, format: 2 }, 'prettier failed with exit status 2'],
  ])('fails on %o', (statuses, message) => {
    expect(() => recordEslintReports({}, recording(statuses))).toThrow(message);
  });
});
