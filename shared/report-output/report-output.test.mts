import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { writeReport } from './report-output.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-report-output-'));

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('writeReport', () => {
  it('writes the report and prints where, with its summary', async () => {
    const printed: unknown[] = [];
    const report = { summary: { total: 0 } };

    await writeReport({
      projectRoot: root,
      outputPath: path.join(root, 'out', 'report.json'),
      report,
      output: { write: (text: unknown) => printed.push(text) > 0 },
    });

    expect(JSON.parse(readFileSync(path.join(root, 'out', 'report.json'), 'utf8'))).toEqual(report);
    expect(JSON.parse(printed.join(''))).toEqual({
      output: path.join('out', 'report.json'),
      total: 0,
    });
  });
});
