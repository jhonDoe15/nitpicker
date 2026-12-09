import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { validatedContainedFile, validatedProjectFile } from '../paths.mts';

const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'eslint-paths-')));
const file = path.join(root, 'a.ts');
writeFileSync(file, 'x');
mkdirSync(path.join(root, 'folder'));
symlinkSync(file, path.join(root, 'link.ts'));

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function thrownMessage(action: () => unknown): string {
  try {
    action();
  } catch (error) {
    return error instanceof Error ? error.message : String(error);
  }
  return 'did not throw';
}

describe('validated project files', () => {
  it('accepts a regular file inside the project', () => {
    expect(validatedProjectFile(root, file)).toEqual({ relativePath: 'a.ts', canonicalPath: file });
  });

  it('rejects the project root and outside files', () => {
    expect(() => validatedProjectFile(root, root)).toThrow(
      `ESLint returned a path outside the analyzed snapshot: ${root}`,
    );
    expect(() => validatedProjectFile(path.join(root, 'folder'), file)).toThrow(
      `ESLint returned a path outside the analyzed snapshot: ${file}`,
    );
  });

  it('rejects missing, directory and symbolic link entries', () => {
    const messages = ['missing.ts', 'folder', 'link.ts'].map((name) => {
      const entry = path.join(root, name);
      return thrownMessage(() => validatedProjectFile(root, entry));
    });

    expect(messages).toEqual(
      ['missing.ts', 'folder', 'link.ts'].map(
        (name) => `ESLint returned a non-regular source file: ${path.join(root, name)}`,
      ),
    );
  });
});

describe('validated contained files', () => {
  it('accepts a regular file inside the root', () => {
    expect(validatedContainedFile(root, './a.ts', 'policy')).toEqual({
      normalizedPath: 'a.ts',
      canonicalPath: file,
    });
  });

  it('rejects paths escaping the root', () => {
    expect(() => validatedContainedFile(root, '../a.ts', 'policy')).toThrow(
      'policy must stay within the project root',
    );
  });

  it('rejects entries that are not regular files', () => {
    const messages = ['missing.ts', 'folder', 'link.ts'].map((name) =>
      thrownMessage(() => validatedContainedFile(root, name, 'policy')),
    );

    expect(messages).toEqual(
      Array(3).fill('policy must resolve to a regular file within its root'),
    );
  });
});
