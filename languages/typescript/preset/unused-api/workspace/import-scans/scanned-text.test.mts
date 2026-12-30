import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { scannedText, textOf } from './scanned-text.mts';

let root: string;

beforeEach(() => {
  root = mkdtempSync(path.join(tmpdir(), 'nitpicker-scanned-text-'));
});

afterEach(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('the imports of a text', () => {
  it('are listed as the compiler pre-scan reads them, with those loaded by a template', () => {
    const text = `import a from 'a';\nexport * from './b';\nconst c = import(\`./c/\${name}\`);\n`;

    expect(scannedText(text)).toEqual({ imports: ['a', './b', './c/'], reexports: true });
  });

  it('come from a file, and a missing one has no text', () => {
    const file = path.join(root, 'plain.ts');
    writeFileSync(file, 'text');

    expect(textOf(file)).toBe('text');
    expect(textOf(path.join(root, 'absent.ts'))).toBeUndefined();
    expect(() => textOf(root)).toThrow('EISDIR: illegal operation on a directory, read');
  });
});
