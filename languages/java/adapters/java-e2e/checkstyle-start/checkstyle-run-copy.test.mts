import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { checkstyleRun, removeCheckstyleFolders } from './checkstyle-run.mts';

const empty = (): { findings: never[] } => ({ findings: [] });
const opened: string[] = [];

afterEach(() => {
  opened.splice(0).forEach((folder) => removeCheckstyleFolders([{ folders: [folder] }]));
});

function fixture(): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-checkstyle-copy-'));
  opened.push(root);
  mkdirSync(path.join(root, 'src'));
  writeFileSync(path.join(root, 'src', 'A.java'), 'class A {}');
  return root;
}

describe('checkstyleRun', () => {
  it('copies the fixture and the added files, runs the default analysis and reads the run', () => {
    const copied: { project: string; present: boolean; added: string }[] = [];
    const collect = (project: string): { findings: never[] } => {
      copied.push({
        project,
        present: existsSync(path.join(project, 'src', 'A.java')),
        added: readFileSync(path.join(project, 'extra', 'B.java'), 'utf8'),
      });
      return empty();
    };

    const run = checkstyleRun(
      { gradle: 'gradlew' },
      { fixture: fixture(), added: { 'extra/B.java': 'class B {}' }, collect },
      {},
    );
    run.folders.forEach((folder) => opened.push(folder));

    expect(copied.map(({ present, added }) => [present, added])).toEqual([[true, 'class B {}']]);
    expect(run.rows).toEqual([]);
    expect(run.sets).toEqual([]);
  });

  it('runs a fixture without added files', () => {
    const run = checkstyleRun({ maven: 'mvn' }, { fixture: fixture(), collect: empty }, {});
    run.folders.forEach((folder) => opened.push(folder));

    expect(run.rows).toEqual([]);
  });

  it('refuses an added file outside the project', () => {
    expect(() =>
      checkstyleRun(
        { gradle: 'gradlew' },
        { fixture: fixture(), added: { '../out.java': '' } },
        {},
      ),
    ).toThrow('The added file ../out.java is outside the project');
  });
});
