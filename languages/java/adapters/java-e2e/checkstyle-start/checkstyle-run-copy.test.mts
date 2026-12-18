import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { collectJavaReport } from '../../java-diff.mts';
import { checkstyleRun, removeCheckstyleFolders } from './checkstyle-run.mts';

vi.mock('../../java-diff.mts', () => ({ collectJavaReport: vi.fn() }));

const collected = vi.mocked(collectJavaReport);
const opened: string[] = [];

afterEach(() => {
  collected.mockReset();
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
    collected.mockImplementation((project) => {
      copied.push({
        project,
        present: existsSync(path.join(project, 'src', 'A.java')),
        added: readFileSync(path.join(project, 'extra', 'B.java'), 'utf8'),
      });
      return { findings: [] } as unknown as ReturnType<typeof collectJavaReport>;
    });

    const run = checkstyleRun(
      { gradle: 'gradlew' },
      { fixture: fixture(), added: { 'extra/B.java': 'class B {}' } },
      {},
    );
    run.folders.forEach((folder) => opened.push(folder));

    expect(copied.map(({ present, added }) => [present, added])).toEqual([[true, 'class B {}']]);
    expect(run.rows).toEqual([]);
    expect(run.sets).toEqual([]);
  });

  it('runs a fixture without added files', () => {
    collected.mockReturnValue({ findings: [] } as unknown as ReturnType<typeof collectJavaReport>);

    const run = checkstyleRun({ maven: 'mvn' }, { fixture: fixture() }, {});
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
