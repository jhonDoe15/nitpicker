import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { startsTestCall } from './top-level-test-call.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-test-call-'));

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function startsWith(text: string): boolean {
  const file = path.join(root, 'sample.ts');
  writeFileSync(file, text);
  return startsTestCall(file);
}

describe('a file that needs a runner to collect it', () => {
  it.each([
    "it('adds', () => {});",
    "import { x } from './x';\n  describe.skip('x', () => {});",
    "test.each([1])('adds %d', () => {});",
    "it.each`a\n${1}`('adds', () => {});",
    "test?.('adds', () => {});",
  ])('calls a test function at its top level: %s', (text) => {
    expect(startsWith(text)).toBe(true);
  });

  it.each([
    "function suite() {\n  it('adds', () => {});\n}",
    "const sample = `\nit('adds', () => {});\n`;",
    "/*\nit('adds', () => {});\n*/",
    "const all = [\n  test('adds'),\n];",
    'test.use = 1;',
    'item(1);',
  ])('is not one that only names a test function elsewhere: %s', (text) => {
    expect(startsWith(text)).toBe(false);
  });

  it('is not one that does not exist', () => {
    expect(startsTestCall(path.join(root, 'gone.ts'))).toBe(false);
  });
});
