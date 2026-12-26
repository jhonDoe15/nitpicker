import { existsSync, readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryRootMaker, writeFiles } from '../../../core/test-support/temporary-roots.mts';
import { javaPolicyOf } from '../adapters/typed/java-values.mts';
import { projectWideReport, reportModuleProjects } from './project-wide.mts';

const temporary = temporaryRootMaker('nitpicker-project-wide-');

type Module = {
  readonly dir: string;
  readonly files: Readonly<Record<string, readonly string[]>>;
  readonly manifest?: Readonly<Record<string, readonly string[]>>;
};

function written(root: string, modules: readonly Module[]) {
  return modules.map(({ dir, files, manifest = {} }) => {
    const reportRoot = path.join(root, dir, 'report');
    mkdirSync(reportRoot, { recursive: true });
    for (const [name, lines] of Object.entries(files)) {
      writeFileSync(path.join(reportRoot, name), lines.map((line) => `${line}\n`).join(''));
    }
    return { reportRoot, key: dir === '' ? 'root' : dir, dir, manifest };
  });
}

function reported(root: string, modules: readonly Module[], kotlin: boolean) {
  const mergedRoot = path.join(root, 'merged');
  const result = projectWideReport(root, {
    projects: reportModuleProjects(written(root, modules), 'root'),
    mergedRoot,
    manifest: {},
    kotlin,
    policy: javaPolicyOf({}),
  });
  return { ...result, merged: (name: string) => readFileSync(path.join(mergedRoot, name), 'utf8') };
}

const CLASSES = 'jdeps-classes.txt';
const EDGES = 'jdeps.txt';

describe('projectWideReport over several modules', () => {
  it('joins the dependencies of the modules under the folder each class is declared in', () => {
    const root = temporary();
    const run = reported(
      root,
      [
        {
          dir: '',
          files: {
            [CLASSES]: ['demo.App', 'Main'],
            [EDGES]: [
              '   demo.App -> demo.Lib',
              '   demo.App -> Main',
              '   demo.App -> java.lang.String',
              '   Main -> demo.Shared',
            ],
          },
        },
        {
          dir: 'lib',
          files: {
            [CLASSES]: ['demo.Lib', 'demo.Shared', 'Bare'],
            [EDGES]: [],
            'permits.txt': ['demo.Lib -> demo.Shared'],
          },
        },
        { dir: 'empty', files: {} },
      ],
      false,
    );

    expect(run.merged(EDGES)).toBe(
      '   demo.App -> lib/demo.Lib\n   demo.App -> Main\n   Main -> lib/demo.Shared\n',
    );
    expect(run.merged(CLASSES)).toBe(
      'demo.App\nMain\nlib/demo.Lib\nlib/demo.Shared\nlib/(root).Bare\n',
    );
    expect(run.merged('permits.txt')).toBe('lib/demo.Lib -> lib/demo.Shared\n');
  });

  it.each([false, true])('reads one root module where it stands, with Kotlin %s', (kotlin) => {
    const root = temporary();
    const run = reported(
      root,
      [{ dir: '', files: { [CLASSES]: ['demo.App'], [EDGES]: [] } }],
      kotlin,
    );

    expect(run.findings.filter((finding) => finding.tool === 'jdeps')).toEqual([]);
    expect(existsSync(path.join(root, 'merged'))).toBe(false);
  });

  it('names the file of a class whose source folder is the module folder itself', () => {
    const root = temporary();
    const run = reported(
      root,
      [
        {
          dir: '',
          files: { [CLASSES]: ['demo.App'], [EDGES]: ['demo.App -> demo.Lib'] },
          manifest: { sourceRoots: [''] },
        },
        {
          dir: 'lib',
          files: { [CLASSES]: ['demo.Lib'], [EDGES]: [] },
          manifest: { sourceRoots: ['lib'] },
        },
      ],
      false,
    );

    expect([
      ...new Set(
        run.findings.filter(({ rule }) => rule === 'module-coupling').map(({ path: file }) => file),
      ),
    ]).toEqual(['demo/App.java', 'lib/demo/Lib.java']);
  });

  it('names the file that declares a class outside its package folder', () => {
    const root = temporary();
    writeFiles(root, {
      'src/main/java/tools/App.java': 'package demo;\n\nclass App {}\n',
      'lib/src/main/groovy/demo/Lib.java': 'package demo;\n\nclass Lib {}\n',
    });
    const run = reported(
      root,
      [
        {
          dir: '',
          files: { [CLASSES]: ['demo.App'], [EDGES]: ['   demo.App -> demo.Lib'] },
          manifest: { sourceRoots: ['src/main/java'] },
        },
        {
          dir: 'lib',
          files: { [CLASSES]: ['demo.Lib', 'demo.Made'], [EDGES]: [] },
          manifest: { sourceRoots: ['lib/src/main/java'] },
        },
      ],
      false,
    );
    const files = run.findings.filter(({ rule }) => rule === 'module-coupling');

    expect([...new Set(files.map(({ path: file }) => file))].toSorted()).toEqual([
      'lib/src/main/groovy/demo/Lib.java',
      'lib/src/main/java/demo/Made.java',
      'src/main/java/tools/App.java',
    ]);
  });

  it('merges nothing when no module listed its classes', () => {
    const root = temporary();
    const run = reported(root, [{ dir: 'empty', files: {} }], false);

    expect(run.findings.filter((finding) => finding.tool === 'jdeps')).toEqual([]);
    expect(existsSync(path.join(root, 'merged'))).toBe(false);
  });

  it('merges the modules of a Kotlin build the same way', () => {
    const root = temporary();
    const run = reported(
      root,
      [
        { dir: 'a', files: { [CLASSES]: ['demo.A'], [EDGES]: ['   demo.A -> demo.B'] } },
        { dir: 'b', files: { [CLASSES]: ['demo.B'], [EDGES]: [] } },
      ],
      true,
    );

    expect(run.merged(EDGES)).toBe('   a/demo.A -> b/demo.B\n');
  });
});
