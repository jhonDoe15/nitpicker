import { describe, expect, it } from 'vitest';
import { lazyTypeScriptApi } from '../../../typescript-api/lazy-typescript-api.mts';
import { composed } from '../edits/text-edits.mts';
import { inMemory, memoryContext, type MemoryFiles } from '../test-support/memory-project.mts';
import type { ProjectGraph } from '../typed/reuse-views.mts';
import { featureInternalsOnlyThroughIndexRecipe } from './entry-point-imports.mts';
import {
  importedNames,
  importLine,
  importSpecifier,
  keptImport,
  retargetEdits,
} from './retarget.mts';

const ts = lazyTypeScriptApi();

function statementOf(source: string) {
  const file = ts.createSourceFile('a.ts', source, ts.ScriptTarget.Latest, true);
  const [first] = file.statements;
  if (first === undefined) {
    throw new TypeError('no statement');
  }
  return first;
}

describe('importedNames', () => {
  it.each([
    ["import { a, b as c, type D } from './x';", [false, false, true]],
    ["import type { a, b, D } from './x';", [true, true, true]],
    ["export { a, b as c, type D } from './x';", [false, false, true]],
    ["export type { a, b, D } from './x';", [true, true, true]],
  ])('reads the names of %s', (source, typeOnly) => {
    const names = importedNames(statementOf(source));

    expect(names?.map((each) => each.typeOnly)).toEqual(typeOnly);
  });

  it.each([
    "require('./x');",
    "import a from './x';",
    "import './x';",
    "import * as all from './x';",
    "export * from './x';",
    "export * as all from './x';",
  ])('reads no names from %s', (source) => {
    expect(importedNames(statementOf(source))).toBeUndefined();
  });
});

describe('keptImport', () => {
  function rebuilt(source: string, keep: number) {
    const node = statementOf(source);
    if (!ts.isImportDeclaration(node) || node.importClause?.namedBindings === undefined) {
      throw new TypeError(`${source} is not a named import`);
    }
    const bindings = node.importClause.namedBindings;
    const elements = ts.isNamedImports(bindings) ? bindings.elements.slice(0, keep) : [];
    return keptImport(node, node.importClause, elements);
  }

  it.each([
    ["import type { a, b } from './x';", 1, "import type { a } from './x';"],
    ["import main, { a } from './x';", 0, "import main from './x';"],
    ["import { a } from './x';", 0, ''],
  ])('rebuilds %s keeping %i names', (source, keep, expected) => {
    expect(rebuilt(source, keep)).toBe(expected);
  });
});

const NO_GRAPH: ProjectGraph = { modules: [] };
const TARGET = 'src/feature/money.ts';
const ENTRY = 'src/feature/index.ts';

function retarget(
  files: MemoryFiles,
  { accepts = (): boolean => true, touched = new Set<string>(), entry = ENTRY } = {},
) {
  const item = { from: 'src/use.ts', target: TARGET, entry, touched, graph: NO_GRAPH };
  return inMemory(files, (project, context) => retargetEdits(context, project, item), { accepts });
}

function appended(result: ReturnType<typeof retarget>, path: string, text: string) {
  return composed(
    text,
    (result.edits ?? []).filter((edit) => edit.path === path),
  );
}

describe('retargetEdits', () => {
  const MONEY = 'export type Cents = number;\nexport const price = 1;\n';
  const RE_EXPORT = "export { price } from './feature/money.js';\n";

  it('points a re-export at the entry and exports the missing name there', () => {
    const files = { 'src/use.ts': RE_EXPORT, [TARGET]: MONEY, [ENTRY]: 'export {};' };
    const result = retarget(files);

    expect(result.touches).toBe(ENTRY);
    expect(appended(result, 'src/use.ts', RE_EXPORT)).toBe(
      "export { price } from './feature/index.js';\n",
    );
    expect(appended(result, ENTRY, 'export {};')).toBe(
      "export {};\nexport { price } from './money.js';\n",
    );
  });

  it('adds a type to an empty entry as a type export', () => {
    const use = "import type { Cents } from './feature/money';\nexport const c: Cents = 1;\n";
    const result = retarget({ 'src/use.ts': use, [TARGET]: MONEY, [ENTRY]: '' });

    expect(appended(result, ENTRY, '')).toBe("export type { Cents } from './money';\n");
  });

  it('touches no entry that already exports the names', () => {
    const files = {
      'src/use.ts': RE_EXPORT,
      [TARGET]: MONEY,
      [ENTRY]: "export { price } from './money.js';\n",
    };

    expect(retarget(files).touches).toBeUndefined();
  });

  it('appends to an entry that does not exist yet', () => {
    const files = { 'src/use.ts': RE_EXPORT, [TARGET]: MONEY };
    const result = retarget(files, { entry: 'src/feature/gone.ts' });

    expect(appended(result, 'src/feature/gone.ts', '')).toBe(
      "export { price } from './money.js';\n",
    );
  });

  const FILES = { 'src/use.ts': RE_EXPORT, [TARGET]: MONEY, [ENTRY]: '' };

  it('waits when another fix already touched the entry', () => {
    expect(retarget(FILES, { touched: new Set([ENTRY]) })).toEqual({ later: true });
  });

  it('declines when the entry is not covered', () => {
    expect(retarget(FILES, { accepts: () => false })).toEqual({
      declined: `${ENTRY} is outside the files --fix covers`,
    });
  });
});

describe('the lines and specifiers of a project', () => {
  const FILES = {
    'src/use.ts': "const a = 1;\nexport { b } from './b.js';\n",
    'src/b.ts': 'export const b = 1;\n',
  };

  it('finds the line that re-exports a module, else the first', () => {
    const lines = inMemory(FILES, (project) => [
      importLine(project, 'src/use.ts', 'src/b.ts'),
      importLine(project, 'src/b.ts', 'src/use.ts'),
    ]);

    expect(lines).toEqual([2, 1]);
  });

  it.each([
    ['./c.ts', 'src/b.ts', './src/b.ts'],
    ['./c.js', 'src/b.js', './src/b.js'],
  ])('writes the extension in the style of %s', (style, target, specifier) => {
    const files = { 'a.ts': `import '${style}';\n`, [target]: 'export {};\n' };

    expect(inMemory(files, (project) => importSpecifier(project, 'a.ts', target))).toBe(specifier);
  });

  it('writes a specifier without an extension where nothing shows a style', () => {
    const files = { 'src/b.ts': 'export const b = 1;\n' };

    expect(inMemory(files, (project) => importSpecifier(project, 'a.ts', 'src/b.ts'))).toBe(
      './src/b',
    );
  });
});

describe('featureInternalsOnlyThroughIndexRecipe', () => {
  it('retargets a re-export of an internal and leaves a feature without an index', () => {
    const app = [
      "export { a } from './features/one/a.js';",
      "import './features/two/b.js';",
      '',
    ].join('\n');
    const plan = featureInternalsOnlyThroughIndexRecipe.plan(
      memoryContext({
        'src/main/app.ts': app,
        'src/main/features/one/a.ts': 'export const a = 1;\n',
        'src/main/features/one/index.ts': "export { a } from './a.js';\n",
        'src/main/features/two/b.ts': 'export {};\n',
      }),
    );

    expect(plan.fixes.map(({ finding }) => finding.line)).toEqual([1]);
  });
});
