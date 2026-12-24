import { mkdirSync, mkdtempSync, rmSync, symlinkSync, truncateSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { filesOf } from '../../../../fix/recipes/extract/test-support/cross-sources.mts';
import { javaExtractInProcess as recipe } from '../../../../fix/recipes/extract/test-support/in-process/java-recipe.mts';
import { readTreeUnits } from '../../batches/tree-batches.mts';
import { meaningProblem } from '../../extract/cross/names/imports.mts';
import { diskProblem, packageScanner } from '../../extract/cross/shared-class.mts';
import { parseJava } from '../../test-support/in-process/java-nodes.mts';

const PACKAGE = 'demo';
const SMALL = 'Small.java';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-arms-'));
const project = path.join(root, 'project');
mkdirSync(path.join(project, PACKAGE), { recursive: true });
writeFileSync(path.join(root, 'Outside.java'), 'class Shared {}');
symlinkSync(path.join(root, 'Outside.java'), path.join(project, PACKAGE, 'Linked.java'));

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function planned(files: Parameters<typeof recipe.plan>[0]['files']) {
  const { fixes, notes = [] } = recipe.plan({ files, projectRoot: '/nonexistent' });
  return [fixes.length, notes.map((note) => note.split('near-duplicate: ').at(-1))];
}

describe('a shared class for two files', () => {
  it('is written beside files that lie at the root of the project', () => {
    const files = filesOf().map((file) => ({ ...file, path: path.basename(file.path) }));
    const { fixes } = recipe.plan({ files, projectRoot: '/nonexistent' });
    const written = fixes.flatMap((fix) =>
      fix.edits.flatMap((edit) => (edit.type === 'write' ? [edit.path] : [])),
    );

    expect(written).toEqual(['SqlAdapters.java']);
  });

  it('is not made when the classes suppress different warnings', () => {
    expect(planned(filesOf({}, { suppress: '@SuppressWarnings("unused")' }))).toEqual([
      0,
      ['the copies carry different @SuppressWarnings annotations'],
    ]);
  });

  it('cannot take the name of a JDK class', () => {
    const scan = packageScanner(project);

    expect(diskProblem({ scan, folders: [], name: 'String' })).toBe(
      'the name String is the name of a class of the JDK',
    );
  });

  it('reads nothing from a file that leads outside the project', () => {
    const scan = packageScanner(project);

    expect(scan([PACKAGE])).toEqual([{ name: 'Linked', text: '' }]);
  });
});

describe('a name the shared code uses', () => {
  it('must mean the same type in both files', () => {
    const sources = ['a', 'b'].map((pack, index) => {
      const text = `import ${pack}.Helper;\nclass C {}\n`;
      return { file: `${String(index)}.java`, text, rootNode: parseJava(text) };
    });

    expect(meaningProblem({ sources, texts: ['Helper.go();'], siblings: new Set() })).toBe(
      'the name Helper means a different type in each file',
    );
  });
});

describe('the batches of source files read from disk', () => {
  it('count no size for a file outside the project', () => {
    const large = 9 * 1024 * 1024;
    writeFileSync(path.join(root, 'Large.java'), '');
    truncateSync(path.join(root, 'Large.java'), large);
    writeFileSync(path.join(project, SMALL), 'class Small {}');
    const batches: unknown[] = [];

    readTreeUnits(
      {
        script: 'trees.mjs',
        root: project,
        files: [SMALL, '../Large.java'],
        subject: 'Java',
      },
      ({ request }) => {
        batches.push(request);
        return [];
      },
    );

    expect(batches).toEqual([{ root: project, files: [SMALL, '../Large.java'] }]);
  });
});
