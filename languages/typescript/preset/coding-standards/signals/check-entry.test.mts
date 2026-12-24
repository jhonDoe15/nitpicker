import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { HEAD_POLICY_ENV } from '../../../../../shared/head-policy.mts';

const CHECK = fileURLToPath(new URL('../check.mts', import.meta.url));
const argv = process.argv;
const exitCode = process.exitCode;

afterEach(() => {
  process.argv = argv;
  process.exitCode = exitCode;
  vi.restoreAllMocks();
  vi.unstubAllEnvs();
});

describe('the coding-standards command', () => {
  it('passes a layout that holds no source files', async () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-standards-entry-'));
    const policy = path.join(root, 'policy.json');
    writeFileSync(
      policy,
      JSON.stringify({ layout: { sourceRoots: ['absent'], testRoots: ['absent-tests'] } }),
    );
    vi.stubEnv(HEAD_POLICY_ENV, policy);
    const errors: string[] = [];
    vi.spyOn(process.stdout, 'write').mockImplementation(() => true);
    vi.spyOn(process.stderr, 'write').mockImplementation((chunk: unknown) => {
      errors.push(String(chunk));
      return true;
    });
    process.argv = [process.execPath, CHECK];
    vi.resetModules();

    await import('../check.mts');
    rmSync(root, { recursive: true, force: true });

    expect([process.exitCode, errors]).toEqual([0, []]);
  });
});
