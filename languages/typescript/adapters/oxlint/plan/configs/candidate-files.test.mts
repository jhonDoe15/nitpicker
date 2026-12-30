import { globSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { candidateFiles } from './candidate-files.mts';

const FILES = [
  'src/a.ts',
  'src/a.test.ts',
  'src/.hidden.ts',
  'src/.config/b.tsx',
  'src/deep/c.js',
  'src/deep/c.json',
  'src/node_modules/pkg/index.ts',
  'node_modules/pkg/index.ts',
  'test/d.spec.tsx',
  'test/e.ts',
  'main.ts',
];
const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-candidates-'));

for (const file of FILES) {
  mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
  writeFileSync(path.join(root, file), '');
}

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('the files a lint run plans', () => {
  it.each([
    [['src/**/*.{ts,tsx}', 'src/**/*.{test,spec}.{ts,tsx}']],
    [['src/**/*.{ts,tsx,js}', 'test/**/*.{ts}', '*.{ts,js}']],
    [['test/**/*.{test,spec}.{ts,tsx}', 'src/**/*.{js}', 'src/a.ts']],
    [['**/*.{ts,tsx}']],
    [['src/**', 'gone/**/*.{ts,tsx}']],
  ])('are the ones Node finds for %j', (globs) => {
    const found = globSync(globs, {
      cwd: root,
      exclude: (entry) => entry === 'node_modules' || entry.endsWith('/node_modules'),
    });

    expect(candidateFiles(root, globs)).toEqual([...new Set(found)].sort());
  });
});
