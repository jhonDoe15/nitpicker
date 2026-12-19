import { fileURLToPath } from 'node:url';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { textOf } from '../../../../../shared/values/readers.mts';

const RUNNER = fileURLToPath(new URL('../../eslint-runner.mts', import.meta.url));

describe('the ESLint adapter process entry', () => {
  const argv = process.argv;
  const exitCode = process.exitCode;

  afterEach(() => {
    process.argv = argv;
    process.exitCode = exitCode;
    vi.restoreAllMocks();
  });

  it('turns a failed run into the exit code', async () => {
    const written: string[] = [];
    vi.spyOn(process.stderr, 'write').mockImplementation((chunk: unknown) => {
      written.push(String(chunk));
      return true;
    });
    process.argv = [process.execPath, RUNNER];
    vi.resetModules();
    await import('../../eslint-runner.mts');

    expect(process.exitCode).toBe(2);
    expect(written).toHaveLength(1);
    expect(textOf(written[0]).startsWith('ESLint differential adapter failed: ')).toBe(true);
  });

  it('runs nothing when the module is only imported', async () => {
    const written: string[] = [];
    vi.spyOn(process.stderr, 'write').mockImplementation((chunk: unknown) => {
      written.push(String(chunk));
      return true;
    });
    process.exitCode = undefined;
    vi.resetModules();
    await import('../../eslint-runner.mts');

    expect([process.exitCode, written]).toEqual([undefined, []]);
  });
});
