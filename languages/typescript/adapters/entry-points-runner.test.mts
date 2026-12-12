import { fileURLToPath } from 'node:url';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  TROUBLESHOOTING_ANCHORS,
  troubleshootingUrl,
} from '../../../shared/messages/troubleshooting.mts';
import { textOf } from '../../../shared/values/readers.mts';
import { hostedRun } from './entry-points-runner.mts';

const RUNNER = fileURLToPath(new URL('./entry-points-runner.mts', import.meta.url));
const FAILURE = `Entry-point differential adapter failed: --source-root is required. See ${textOf(
  troubleshootingUrl(TROUBLESHOOTING_ANCHORS.typescriptToolFails),
)}\n`;

describe('the entry-point adapter run', () => {
  it('reports a missing source root on the error stream', async () => {
    const written: string[] = [];
    const output = {
      stdout: { write: (text: string) => written.push(`out:${text}`) },
      stderr: { write: (text: string) => written.push(`err:${text}`) },
    };

    expect(await hostedRun([], output)).toBe(2);
    expect(written).toEqual([`err:${FAILURE}`]);
  });
});

describe('the entry-point adapter process entry', () => {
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
    await import('./entry-points-runner.mts');

    expect([process.exitCode, written]).toEqual([2, [FAILURE]]);
  });
});
