import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { OUTSIDE_PROJECT } from '../../../../../../shared/engine/engine-rows.mts';
import { answeredOutside } from './outside-project.mts';

const projectRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-outside-project-'));
const projectConfigPath = path.join(projectRoot, 'tsconfig.json');

mkdirSync(path.join(projectRoot, 'src'));
mkdirSync(path.join(projectRoot, 'scripts'));
writeFileSync(
  projectConfigPath,
  JSON.stringify({
    compilerOptions: { allowJs: true, types: [], lib: ['ES2022'] },
    include: ['src'],
  }),
);
for (const file of ['src/a.ts', 'src/a.js', 'src/b.ts', 'scripts/c.ts']) {
  writeFileSync(path.join(projectRoot, file), 'export const value = 1;\n');
}

afterAll(() => {
  rmSync(projectRoot, { recursive: true, force: true });
});

function outsideRow(file: string) {
  return { file, rule: '!types', line: 1, column: 1, message: OUTSIDE_PROJECT };
}

const findings = ['src/a.js', 'src/b.ts', 'scripts/c.ts'].map(outsideRow);

describe('files the engine finds outside the TypeScript project', () => {
  it('answers files the project file leaves out, and hands back the ones it names', () => {
    const answered = answeredOutside({ projectRoot, projectConfigPath }, findings);

    expect(['src/a.js', 'src/b.ts', 'scripts/c.ts', 'src/a.ts'].map(answered)).toEqual([
      true,
      false,
      true,
      false,
    ]);
  });

  it('hands every file back without a project file of its own or one that reads', () => {
    const missing = path.join(projectRoot, 'missing.json');
    const without = answeredOutside({ projectRoot, projectConfigPath: undefined }, findings);
    const unread = answeredOutside({ projectRoot, projectConfigPath: missing }, findings);

    expect([without('scripts/c.ts'), unread('scripts/c.ts')]).toEqual([false, false]);
  });

  it('reads no project file when no file is outside it', () => {
    const answered = answeredOutside({ projectRoot, projectConfigPath }, [], () => {
      throw new Error('read the project file');
    });

    expect(answered('src/a.js')).toBe(false);
  });
});
