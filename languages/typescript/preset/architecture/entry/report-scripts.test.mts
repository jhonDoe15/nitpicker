import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { HEAD_POLICY_ENV } from '../../../../../shared/head-policy.mts';

const PRESET = 'languages/typescript/preset';
const TEST_RUNTIME = '../../test-runtime/report.mts';
const ENTRY_POINTS = '../../entry-points/report.mts';
const exitCode = process.exitCode;
const roots: string[] = [];

afterEach(() => {
  process.exitCode = exitCode;
  vi.restoreAllMocks();
  vi.unstubAllEnvs();
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

async function run(script: string, fixture: string): Promise<string> {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-report-script-'));
  roots.push(root);
  const policy = path.join(root, 'policy.json');
  const sourceRoots = [`${PRESET}/${fixture}/src/main`];
  const testRoots = [`${PRESET}/${fixture}/tests`];
  writeFileSync(policy, JSON.stringify({ layout: { sourceRoots, testRoots } }));
  vi.stubEnv(HEAD_POLICY_ENV, policy);
  const written: string[] = [];
  vi.spyOn(process.stdout, 'write').mockImplementation((chunk: unknown) => {
    written.push(String(chunk));
    return true;
  });
  process.exitCode = 0;
  vi.resetModules();
  await import(script);
  return written.join('');
}

describe('the report commands', () => {
  it.each([
    [TEST_RUNTIME, 'test-runtime/fixtures/positive', 0, []],
    [
      TEST_RUNTIME,
      'test-runtime/fixtures/negative',
      1,
      [
        'no-production-runtime\tgenerated.test.ts',
        'no-production-runtime\tnone.test.ts',
        'type-only-production-dependency\ttype-only.test.ts',
      ],
    ],
    [ENTRY_POINTS, 'entry-points/fixtures/allowed', 0, []],
    [
      ENTRY_POINTS,
      'entry-points/fixtures/signals',
      1,
      [
        'NO ENTRY POINT',
        'NOT EXPORTED',
        'PUBLIC ALTERNATIVE',
        'PUBLIC ALTERNATIVE',
        'PUBLIC ALTERNATIVE',
      ],
    ],
  ])('%s over %s exits %i', async (script, fixture, code, listed) => {
    const output = await run(script, fixture);
    const lines = output
      .split('\n')
      .filter((line) => /^(?:no-|type-only-|PUBLIC |NOT |NO )/u.test(line))
      .map((line) =>
        script === ENTRY_POINTS ? line.split('\t')[0] : line.replace(/\t.*\//u, '\t'),
      )
      .toSorted((left, right) => String(left).localeCompare(String(right)));

    expect([process.exitCode, lines]).toEqual([code, listed]);
  });
});
