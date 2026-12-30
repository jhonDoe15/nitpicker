import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { findEngine } from '../engine/engine-binary.mts';
import { runEngineSync } from '../engine/engine-run.mts';
import { findNearDuplicates } from './engine.mts';
import { COPIES } from './test-support/copies.mts';
import { javascriptUnits } from './test-support/javascript.mts';

const folder = mkdtempSync(path.join(tmpdir(), 'near-findings-'));
const input = path.join(folder, 'units.jsonl');
const output = path.join(folder, 'findings.jsonl');
const LIMIT_MS = 60_000;

function written(value: unknown): unknown {
  return JSON.parse(JSON.stringify(value));
}

describe('near-duplicate findings from the engine', () => {
  afterAll(() => {
    rmSync(folder, { recursive: true, force: true });
  });

  it('match the JavaScript judging finding for finding', () => {
    const units = javascriptUnits(COPIES, { file: 'copies.js' });
    const lines = units.flatMap(({ tree, ...header }) => [header, tree]);
    writeFileSync(input, lines.map((line) => `${JSON.stringify(line)}\n`).join(''));

    const { status, stderr } = runEngineSync(
      ['near-duplicate-findings', '--in', input, '--out', output],
      { binary: findEngine(process.env), timeoutMs: LIMIT_MS },
    );

    expect({ status, stderr }).toEqual({ status: 0, stderr: '' });
    const found = readFileSync(output, 'utf8')
      .split('\n')
      .filter(Boolean)
      .map((line): unknown => JSON.parse(line));
    const expected = findNearDuplicates(units);
    expect(expected.length).toBeGreaterThan(0);
    expect(found).toHaveLength(expected.length);
    expect(found).toEqual(expect.arrayContaining(written(expected) as unknown[]));
  });
});
