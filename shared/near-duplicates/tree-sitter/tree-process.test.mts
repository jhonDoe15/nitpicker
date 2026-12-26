import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { runTreeProcess } from './tree-process.mts';

const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-tree-process-'));

afterAll(() => {
  rmSync(folder, { recursive: true, force: true });
});

function scriptOf(name: string, source: string): string {
  const file = path.join(folder, name);
  writeFileSync(file, source);
  return file;
}

describe('runTreeProcess', () => {
  const run = (script: string, maxOutputBytes?: number) => () =>
    runTreeProcess({ script, request: {}, subject: 'demo', maxOutputBytes });
  const failure = (reason: string) =>
    new Error(`Reading demo syntax trees for near-duplicate detection failed: ${reason}`);

  it('answers with the JSON the process wrote', () => {
    const script = scriptOf('answers.mjs', "process.stdout.write('[1]');");

    expect(run(script)()).toEqual([1]);
  });

  it('fails with the last line the process wrote', () => {
    const script = scriptOf('fails.mjs', "console.error('first\\nlast'); process.exit(1);");

    expect(run(script)).toThrow(failure('last'));
  });

  it('fails with what an uncaught error said, not the version Node prints after it', () => {
    const script = scriptOf('throws.mjs', "throw new TypeError('no tree');");

    expect(run(script)).toThrow(failure('TypeError: no tree'));
  });

  it('fails with why the process was stopped', () => {
    const script = scriptOf('chatty.mjs', "process.stdout.write('0123456789');");

    expect(run(script, 1)).toThrow(failure(`spawnSync ${process.execPath} ENOBUFS`));
  });
});
