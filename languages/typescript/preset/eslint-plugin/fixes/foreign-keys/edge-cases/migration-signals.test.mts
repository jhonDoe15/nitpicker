import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { hasMigrationSignal } from '../migration-signals.mts';

const roots: string[] = [];
afterAll(() => {
  for (const root of roots) {
    rmSync(root, { recursive: true, force: true });
  }
});

function signalIn(manifest: string): boolean {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-migration-signal-'));
  roots.push(root);
  writeFileSync(path.join(root, 'package.json'), manifest);
  return hasMigrationSignal(path.join(root, 'order.ts'), 'export {};');
}

describe('migration signals in a package manifest', () => {
  it.each(['{', '"text"'])('counts the unreadable manifest %s as a signal', (manifest) => {
    expect(signalIn(manifest)).toBe(true);
  });
});
