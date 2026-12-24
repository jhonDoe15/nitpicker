import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, describe, expect, it, vi } from 'vitest';

const MEASURE = fileURLToPath(new URL('./measure.mts', import.meta.url));

function runWith(argv: readonly string[]): Promise<unknown> {
  vi.stubGlobal('process', { ...process, argv: [...argv] });
  vi.resetModules();
  return import('./measure.mts');
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe('measure as a script', () => {
  it('blends no reports into an empty weight table when it is the entry point', async () => {
    const written: string[] = [];
    const stdout = { write: (text: string) => written.push(text) };
    vi.stubGlobal('process', { ...process, argv: ['node', MEASURE, '--blend'], stdout });
    vi.resetModules();

    await import('./measure.mts');

    expect(written).toEqual(['{}\n']);
  });

  it('blends a report without costs into nothing', async () => {
    const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-blend-'));
    const report = path.join(folder, 'report.json');
    writeFileSync(report, '{}\n');
    const written: string[] = [];
    const stdout = { write: (text: string) => written.push(text) };
    vi.stubGlobal('process', { ...process, argv: ['node', MEASURE, '--blend', report], stdout });
    vi.resetModules();

    await import('./measure.mts');

    expect(written).toEqual(['{}\n']);
    rmSync(folder, { recursive: true, force: true });
  });

  it('does nothing when another script is the entry point', async () => {
    const write = vi.spyOn(process.stdout, 'write');

    await runWith(['node', fileURLToPath(import.meta.url), '--blend']);

    expect(write).not.toHaveBeenCalled();
  });

  it('does nothing without an entry point', async () => {
    const write = vi.spyOn(process.stdout, 'write');

    await runWith(['node']);

    expect(write).not.toHaveBeenCalled();
  });
});
