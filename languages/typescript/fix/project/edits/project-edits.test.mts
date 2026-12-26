import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';
import { inMemory, type MemoryFiles } from '../test-support/memory-project.mts';
import type { FixContext, Project } from '../typed/project-types.mts';
import { exportsName, fileReferenceProblem, symbolReferenceProblem } from './declines.mts';
import { planFileMove } from './file-move.mts';
import { packageEntryProblem, templateImporterProblem } from './hidden-importers.mts';
import { renameEdits } from './symbol-rename.mts';
import { changesToEdits } from './text-edits.mts';
import { verifyEdits } from './verify-edits.mts';

const { temporaryRoot } = useGitFixtures();
const TARGET = 'src/target.ts';
const TARGET_TEXT = 'export const value = 1;\n';

function withTarget(files: MemoryFiles): MemoryFiles {
  return { [TARGET]: TARGET_TEXT, ...files };
}

function fileProblem(source: string): string | undefined {
  return inMemory(withTarget({ 'src/use.ts': source }), (project) =>
    fileReferenceProblem(project, TARGET),
  );
}

function symbolProblem(source: string): string | undefined {
  return inMemory(withTarget({ 'src/use.ts': source }), (project) =>
    symbolReferenceProblem(project, { target: TARGET, exportName: 'value' }),
  );
}

describe('fileReferenceProblem', () => {
  it.each([
    'export const load = (name: string) => import(name);\n',
    'export const load = (name: string) => require(`./${name}`);\n',
  ])('declines %j, which could load the module', (source) => {
    expect(fileProblem(source)).toBe('src/use.ts loads a module with a computed path');
  });

  it.each([
    'export const load = (name: string) => import(`package/${name}`);\n',
    'export const load = (name: string) => import(`./other/${name}`);\n',
    'export const load = (name: string) => import(`/elsewhere/${name}`);\n',
  ])('accepts %j, which cannot load the module', (source) => {
    expect(fileProblem(source)).toBeUndefined();
  });

  it('declines a string that names the module', () => {
    expect(fileProblem("vi.mock('./target.js');\nvi.mock('./other.js');\n")).toBe(
      'src/use.ts names the module in a string',
    );
  });

  it('passes over a listed file that is not part of the program', () => {
    const problem = inMemory(withTarget({ 'data.css': 'body {}\n' }), (project) =>
      fileReferenceProblem(project, TARGET),
    );

    expect(problem).toBeUndefined();
  });
});

describe('symbolReferenceProblem', () => {
  const NAMESPACE = "import * as all from './target.js';\n";

  it.each(["all['value']", 'all[key]'])('declines a read of %s', (access) => {
    expect(symbolProblem(`${NAMESPACE}declare const key: 'value';\n${access};\n`)).toBe(
      'src/use.ts reads the export by a string key',
    );
  });

  it('accepts a read of another export by its key', () => {
    expect(symbolProblem(`${NAMESPACE}all['other'];\n`)).toBeUndefined();
  });

  it('declines a template that may import the module', () => {
    const root = temporaryRoot('nitpicker-project-edits-');
    writeFileSync(path.join(root, 'page.md'), 'see target\n');

    const problem = inMemory(
      withTarget({}),
      (project) => symbolReferenceProblem(project, { target: TARGET, exportName: 'value' }),
      { projectRoot: root },
    );

    expect(problem).toBe('page.md may import the module');
  });
});

describe('the importers outside the program', () => {
  it.each([
    ['src/util/index.ts', 'util'],
    ['index.ts', 'index'],
  ])('are found for %s by the name %s', (target, stem) => {
    const root = temporaryRoot('nitpicker-project-edits-');
    writeFileSync(path.join(root, 'page.md'), `see ${stem}\n`);

    expect(templateImporterProblem(root, target)).toBe('page.md may import the module');
  });

  it('include no entry point where there is no manifest', () => {
    expect(packageEntryProblem('/nitpicker-no-such-project', TARGET)).toBeUndefined();
  });
});

describe('exportsName', () => {
  it('finds no export of a file outside the program', () => {
    expect(inMemory(withTarget({}), (project) => exportsName(project, 'gone.ts', 'value'))).toBe(
      false,
    );
  });
});

describe('changesToEdits', () => {
  it('refuses a change to a file outside the project', () => {
    const edits = inMemory(withTarget({}), (project) =>
      changesToEdits(project, [{ fileName: '/elsewhere.ts', textChanges: [] }], () => true),
    );

    expect(edits).toBeUndefined();
  });
});

describe('renameEdits', () => {
  function rename(offset: number, accepts: (name: string) => boolean) {
    return inMemory(withTarget({}), (project) =>
      renameEdits(project, { name: TARGET, offset, newName: 'next', accepts }),
    );
  }

  it('declines where nothing can be renamed', () => {
    expect(rename(0, () => true)).toEqual({
      declined: 'the language service finds no rename locations',
    });
  });

  it('declines a reference in a file --fix does not cover', () => {
    expect(rename(TARGET_TEXT.indexOf('value'), () => false)).toEqual({
      declined: 'a reference sits in a file --fix does not cover',
    });
  });
});

describe('planFileMove', () => {
  function move(
    files: MemoryFiles,
    { from = TARGET, to = 'src/moved.ts' } = {},
    overrides: Partial<FixContext> = {},
  ) {
    const work = (project: Project, context: FixContext) =>
      planFileMove(context, project, { from, to });
    return inMemory(withTarget(files), work, overrides);
  }

  it.each([
    [{ to: TARGET }, 'the file is already there'],
    [{ to: '../out.ts' }, '../out.ts is outside the files --fix covers'],
    [{ to: 'src/use.ts' }, 'src/use.ts is taken'],
  ])('declines a move to %j', (move_, reason) => {
    expect(move({ 'src/use.ts': '' }, move_)).toEqual({ declined: reason });
  });

  it('declines when an importer sits outside the covered files', () => {
    const importer = { 'src/use.ts': "import { value } from './target.js';\nvalue;\n" };

    expect(move(importer, {}, { accepts: (name) => name !== 'src/use.ts' })).toEqual({
      declined: 'an importer sits in a file --fix does not cover',
    });
  });

  it('declines a move that adds errors', () => {
    const files = { 'src/a.ts': 'export const a: number = 1;\n' };

    expect(move(files, { from: 'src/a.ts', to: 'src/a.js' })).toEqual({
      declined: 'the change would add errors to src/a.js',
    });
  });

  it('rewrites the imports of a moved file as it moves it', () => {
    const files = { 'src/a.ts': "import { value } from './target.js';\nexport const a = value;\n" };

    expect(move(files, { from: 'src/a.ts', to: 'lib/a.ts' })).toEqual({
      edits: [
        { type: 'delete', path: 'src/a.ts' },
        {
          type: 'write',
          path: 'lib/a.ts',
          text: "import { value } from '../src/target.js';\nexport const a = value;\n",
        },
      ],
    });
  });
});

describe('verifyEdits', () => {
  function verify(edits: Parameters<typeof verifyEdits>[2]) {
    const files = withTarget({ 'src/use.ts': USE });
    return inMemory(files, (project, context) => verifyEdits(context, project, edits));
  }

  const USE = "import { value } from './target.js';\nexport const a = value;\n";

  it.each([
    [
      'deletes a module a written file still imports',
      [
        { type: 'delete', path: TARGET },
        { type: 'write', path: 'src/use.ts', text: USE },
      ],
      'src/use.ts',
    ],
    ['deletes a module its importer keeps using', [{ type: 'delete', path: TARGET }], 'src/use.ts'],
    [
      'moves a module away from its importer',
      [{ type: 'move', from: TARGET, to: 'src/moved.ts' }],
      'src/use.ts',
    ],
    [
      'overwrites it without the export',
      [{ type: 'write', path: TARGET, text: 'export {};\n' }],
      'src/use.ts',
    ],
    [
      'moves a file away from what it imports',
      [{ type: 'move', from: 'src/use.ts', to: 'use.ts' }],
      'use.ts',
    ],
  ])('refuses a change that %s', (_name, edits, broken) => {
    expect(verify(edits)).toBe(`the change would add errors to ${broken}`);
  });

  it('accepts a delete together with the only importer', () => {
    expect(
      verify([
        { type: 'delete', path: TARGET },
        { type: 'delete', path: 'src/use.ts' },
      ]),
    ).toBeUndefined();
  });

  it('refuses an edit that writes an error into a new file', () => {
    expect(verify([{ type: 'replace', path: 'src/new.ts', start: 0, end: 0, text: '=' }])).toBe(
      'the change would add errors to src/new.ts',
    );
  });
});
