import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { parsedCpdReport } from './parsed-report.mts';

let reportRoot = '';

function written(line: number): { reportRoot: string; xml: string } {
  const xml =
    '<pmd-cpd><duplication lines="3" tokens="100">' +
    `<file path="A.java" line="${String(line)}" endline="9"/>` +
    '</duplication></pmd-cpd>';
  writeFileSync(path.join(reportRoot, 'cpd.xml'), xml);
  return { reportRoot, xml };
}

function asIs(file: string): string {
  return file;
}

beforeEach(() => {
  reportRoot = mkdtempSync(path.join(tmpdir(), 'cpd-parsed-'));
});

afterEach(() => {
  rmSync(reportRoot, { recursive: true, force: true });
});

describe('parsedCpdReport', () => {
  it('parses an unchanged report once per project root', () => {
    const read = written(1);
    const first = parsedCpdReport(read, '/project', asIs);
    expect(parsedCpdReport(read, '/project', asIs)).toBe(first);
    expect(parsedCpdReport(read, '/other', asIs)).not.toBe(first);
  });

  it('parses a rewritten report again', () => {
    parsedCpdReport(written(1), '/project', asIs);
    const again = parsedCpdReport(written(22), '/project', asIs);
    expect(again.duplications[0]?.ranges[0]?.line).toBe(22);
  });
});
