import { rmSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterAll, afterEach, describe, expect, it, vi } from 'vitest';
import { jsonFile } from '../../../shared/values/json/json-file.mts';
import { RECORDED_FILE } from './record.mts';

const root = path.resolve(import.meta.dirname, '../../..');
const ENTRY = fileURLToPath(new URL('./run-recorded.mts', import.meta.url));
const output = path.join(root, 'reports', 'recorded-entry-test');

afterAll(() => {
  rmSync(output, { recursive: true, force: true });
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('running a command with its coverage recorded', () => {
  it('runs the command it is given and writes the recording', async () => {
    const running = {
      ...process,
      argv: ['node', ENTRY, output, process.execPath, '-e', ''],
      exitCode: 1,
    };
    vi.stubGlobal('process', running);
    vi.resetModules();

    await import('./run-recorded.mts');

    expect(running.exitCode).toBe(0);
    expect(jsonFile(path.join(output, RECORDED_FILE))).toEqual({});
  });
});
