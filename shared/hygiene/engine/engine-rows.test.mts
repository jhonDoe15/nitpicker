import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { engineHygieneFindings } from './engine-rows.mts';

const folders: string[] = [];

afterEach(() => {
  for (const folder of folders.splice(0)) {
    rmSync(folder, { recursive: true, force: true });
  }
});

function engineThat(script: string): string {
  const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-fake-engine-'));
  folders.push(folder);
  const binary = path.join(folder, 'engine');
  writeFileSync(binary, `#!/bin/sh\n${script}\n`, { mode: 0o755 });
  return binary;
}

describe('engineHygieneFindings', () => {
  it('names the engine command that failed and what it said', () => {
    const binary = engineThat('echo "  broken index  " >&2; exit 1');

    expect(() =>
      engineHygieneFindings({
        tool: 'hygiene',
        binary,
        rules: new Set(),
        commandArguments: () => ['migration-check'],
      }),
    ).toThrow(new Error('nitpicker-engine migration-check failed: broken index'));
  });
});
