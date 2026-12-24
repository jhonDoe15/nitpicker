import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterAll, afterEach, describe, expect, it, vi } from 'vitest';
import { jsonFile } from '../../../shared/values/json/json-file.mts';
import { addRecordedCoverage } from './add-recorded.mts';
import { RECORDED_FILE } from './record.mts';

const ENTRY = fileURLToPath(new URL('./add-recorded.mts', import.meta.url));
const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-add-'));

function at(line: number, column = 0) {
  return { start: { line, column }, end: { line, column: column + 1 } };
}

function covered(line: number, counts: readonly number[], count: number) {
  return {
    statementMap: { '0': at(line) },
    fnMap: { '0': { name: 'f', loc: at(line) } },
    branchMap: { '0': { type: 'if', loc: at(line) } },
    s: { '0': count },
    f: { '0': count },
    b: { '0': counts },
  };
}

function written(name: string, contents: unknown): string {
  const file = path.join(root, name);
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(file, JSON.stringify(contents));
  return file;
}

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('adding the coverage the end-to-end suites recorded', () => {
  it('adds counts to the entries the test shards know', () => {
    const results = written('results.json', { '/a.mts': covered(1, [1, 0], 1) });
    written(path.join('runs', '1', RECORDED_FILE), { '/a.mts': covered(1, [0, 2], 2) });
    written(path.join('runs', '2', RECORDED_FILE), { '/a.mts': covered(1, [3], 1) });

    const shards = addRecordedCoverage(results, path.join(root, 'runs'));

    expect(shards).toBe(2);
    expect(jsonFile(results)).toEqual({ '/a.mts': covered(1, [4, 2], 4) });
  });

  it('never adds an entry or a file', () => {
    const results = written('same.json', { '/a.mts': covered(1, [1, 0], 1) });
    written(path.join('other', '1', RECORDED_FILE), {
      '/a.mts': covered(9, [5, 5], 5),
      '/b.mts': covered(1, [1, 1], 1),
    });

    addRecordedCoverage(results, path.join(root, 'other'));

    expect(jsonFile(results)).toEqual({ '/a.mts': covered(1, [1, 0], 1) });
  });

  it('keeps the results when nothing was recorded', () => {
    const results = written('alone.json', { '/a.mts': covered(1, [1, 0], 1) });

    expect(addRecordedCoverage(results, path.join(root, 'absent'))).toBe(0);
    expect(jsonFile(results)).toEqual({ '/a.mts': covered(1, [1, 0], 1) });
  });

  it('runs as a script', async () => {
    const results = written('script.json', {});
    const lines: string[] = [];
    const stdout = { write: (text: string) => lines.push(text) };
    vi.stubGlobal('process', { ...process, argv: ['node', ENTRY, results, 'absent'], stdout });
    vi.resetModules();

    await import('./add-recorded.mts');

    expect(lines).toEqual(['added the coverage of 0 end-to-end shards\n']);
  });

  it('does nothing without an entry point', async () => {
    const lines: string[] = [];
    const stdout = { write: (text: string) => lines.push(text) };
    vi.stubGlobal('process', { ...process, argv: ['node'], stdout });
    vi.resetModules();

    await import('./add-recorded.mts');

    expect(lines).toEqual([]);
  });
});
