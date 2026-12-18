import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { isProjectFile, projectFile } from './project-file.mts';

const base = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-project-file-')));
const root = path.join(base, 'project');
mkdirSync(path.join(root, 'src'), { recursive: true });
writeFileSync(path.join(root, 'src/main.ts'), 'export const main = 1;\n');
writeFileSync(path.join(base, 'outside.ts'), 'export const outside = 1;\n');
symlinkSync(path.join(base, 'outside.ts'), path.join(root, 'src/escape.ts'));
symlinkSync(root, path.join(root, 'src/self'));

afterAll(() => {
  rmSync(base, { recursive: true, force: true });
});

const WITHIN = `Analyzer path must stay within the project folder ${root}`;

describe.skipIf(process.platform === 'win32')('a project file', () => {
  it.each(['src/main.ts', path.join(root, 'src/main.ts')])('is %s inside the project', (file) => {
    expect(isProjectFile(root, file)).toBe(true);
    expect(projectFile(root, file)).toBe('src/main.ts');
  });

  it.each([
    ['a path beside the project', '../outside.ts'],
    ['a link out of the project', 'src/escape.ts'],
    ['a link to the project itself', 'src/self'],
  ])('is not %s', (_, file) => {
    expect(isProjectFile(root, file)).toBe(false);
  });

  it.each([
    [
      'a path beside the project',
      '../outside.ts',
      `${WITHIN}: ../outside.ts is ../outside.ts from it`,
    ],
    [
      'a link out of the project',
      'src/escape.ts',
      `${WITHIN}: src/escape.ts is ../outside.ts from it`,
    ],
    ['a link to the project itself', 'src/self', `${WITHIN}: src/self is . from it`],
  ])('names the way out for %s', (_, file, message) => {
    expect(() => projectFile(root, file)).toThrow(message);
  });

  it('is a file, not a folder', () => {
    expect(() => projectFile(root, 'src')).toThrow('Analyzer returned a non-file path: src');
  });
});
