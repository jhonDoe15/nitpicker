import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { jsonFile } from './json-file.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-json-file-'));

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('jsonFile', () => {
  it('names the file that holds a truncated report', () => {
    const file = path.join(root, 'report.json');
    writeFileSync(file, '{"modules": [');

    expect(() => jsonFile(file)).toThrow(`Cannot read ${file} as JSON: `);
    expect(() => jsonFile(file)).toThrow(SyntaxError);
  });
});

describe('a file that cannot be read', () => {
  it('keeps the file system error', () => {
    expect(() => jsonFile(import.meta.dirname)).toThrow(/^EISDIR/u);
  });
});
