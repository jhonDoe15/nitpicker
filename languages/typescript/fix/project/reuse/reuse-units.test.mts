import { describe, expect, it } from 'vitest';
import { resolveLayoutFor } from '../../../preset/layout.mts';
import { lazyTypeScriptApi } from '../../../typescript-api/lazy-typescript-api.mts';
import { inMemory, type MemoryFiles } from '../test-support/memory-project.mts';
import type { Planned } from '../typed/project-types.mts';
import {
  fullLayoutOf,
  withSymbol,
  type ProjectGraph,
  type ToolFinding,
} from '../typed/reuse-views.mts';
import { declarationOf, importInsertion } from './declarations.mts';
import { canonicalOf, copyEdits } from './duplicate-definition.mts';
import { planImporter } from './name-collision.mts';
import { reachable } from '../graph/reachable.mts';
import { findingLine } from './reuse-findings.mts';

const ts = lazyTypeScriptApi();
const CLASSIFICATION: ToolFinding['classification'] = 'enforceable';

function finding(path: string, symbol = 'pick') {
  return {
    tool: 'structure',
    rule: 'duplicate-definition',
    path,
    symbol,
    identity: symbol,
    message: '',
    classification: CLASSIFICATION,
  };
}

describe('reachable', () => {
  it('stops at a dependency that is not a module of the graph', () => {
    const graph = {
      modules: [
        {
          source: 'a.ts',
          dependencies: [{ resolved: 'gone.ts', module: './gone.js', dependencyTypes: [] }],
        },
      ],
    };

    expect(reachable(graph, 'a.ts', 'z.ts')).toBe(false);
  });
});

describe('declarations', () => {
  const file = ts.createSourceFile(
    'a.ts',
    "import { a } from './a.js';\n",
    ts.ScriptTarget.Latest,
    true,
  );

  it('finds nothing without a file', () => {
    expect(declarationOf(undefined, 'a')).toBeUndefined();
  });

  it('adds an import after the last one', () => {
    expect(importInsertion('a.ts', file, 'import b;')).toEqual({
      type: 'replace',
      path: 'a.ts',
      start: 27,
      end: 27,
      text: '\nimport b;',
    });
  });
});

describe('the reuse views', () => {
  it('drops a finding that names no symbol', () => {
    const unnamed = {
      tool: 'structure',
      rule: 'r',
      path: 'a.ts',
      message: '',
      identity: 'a',
      classification: CLASSIFICATION,
    };

    expect(withSymbol(unnamed)).toEqual([]);
  });

  it('refuses a layout without path matchers', () => {
    const layout = { ...resolveLayoutFor(), isSourceUnderRoot: undefined };

    expect(() => fullLayoutOf({ layout })).toThrow(
      new TypeError('The project layout is missing its path matchers'),
    );
  });

  it.each([
    [{ line: 7 }, 7],
    [undefined, 1],
  ])('reads the line of a finding at %j', (location, line) => {
    expect(findingLine({ location })).toBe(line);
  });
});

function textsOf(planned: Planned | undefined) {
  return planned?.edits?.map((edit) => ('text' in edit ? edit.text : edit.type));
}

const NO_GRAPH: ProjectGraph = { modules: [] };

function copy(
  files: MemoryFiles,
  { accepts = (): boolean => true, graph = NO_GRAPH, canonical = 'src/a.ts' } = {},
) {
  return inMemory(
    files,
    (project, context) => {
      const found = canonicalOf(project, [canonical], 'pick');
      return found === undefined
        ? undefined
        : copyEdits(context, project, { finding: finding('src/b.ts'), canonical: found, graph });
    },
    { accepts },
  );
}

describe('canonicalOf', () => {
  it('passes over a copy that declares nothing of the name', () => {
    const files = { 'src/a.ts': 'export const other = 1;\n' };

    expect(inMemory(files, (project) => canonicalOf(project, ['src/a.ts'], 'pick'))).toBe(
      undefined,
    );
  });

  it('takes the first path when no copy is exported', () => {
    const files = { 'src/b.ts': 'const pick = 1;\n', 'src/a.ts': 'const pick = 1;\n' };

    expect(
      inMemory(files, (project) => canonicalOf(project, ['src/b.ts', 'src/a.ts'], 'pick')?.path),
    ).toBe('src/a.ts');
  });
});

describe('copyEdits', () => {
  const TYPE = 'type pick = number;\nexport const a: pick = 1;\n';

  it('imports a copied type as a type and exports it where it was', () => {
    const planned = copy({ 'src/a.ts': `export ${TYPE}`, 'src/b.ts': `export ${TYPE}` });

    expect(planned?.edits).toEqual([
      {
        type: 'replace',
        path: 'src/b.ts',
        start: 0,
        end: 26,
        text: "import type { pick } from './a';\nexport type { pick };",
      },
    ]);
  });

  it('adds the import apart from a local copy it removes, and exports the kept one', () => {
    const files = {
      'src/a.ts': 'const pick = 1;\n',
      'src/b.ts':
        "import { other } from './c.js';\n\nconst pick = 1;\nexport const b = pick + other;\n",
      'src/c.ts': 'export const other = 1;\n',
    };

    expect(copy(files)?.edits).toEqual([
      { type: 'replace', path: 'src/b.ts', start: 33, end: 49, text: '' },
      {
        type: 'replace',
        path: 'src/b.ts',
        start: 31,
        end: 31,
        text: "\nimport { pick } from './a.js';",
      },
      { type: 'replace', path: 'src/a.ts', start: 0, end: 0, text: 'export ' },
    ]);
  });

  const PAIR = { 'src/a.ts': 'export const pick = 1;\n', 'src/b.ts': 'const pick = 1;\n' };

  it.each([
    [
      'the copy is not a plain declaration',
      { 'src/a.ts': PAIR['src/a.ts'], 'src/b.ts': 'const pick = 1, two = 2;\n' },
      {},
      'pick is not a plain top-level declaration',
    ],
    [
      'importing would add a cycle',
      PAIR,
      {
        graph: {
          modules: [
            {
              source: 'src/a.ts',
              dependencies: [{ resolved: 'src/b.ts', module: './b.js', dependencyTypes: [] }],
            },
          ],
        },
      },
      'src/a.ts imports src/b.ts, so importing it would add a cycle',
    ],
    [
      'a copy is not covered',
      PAIR,
      { accepts: () => false },
      'a copy sits in a file --fix does not cover',
    ],
    [
      'the change adds errors',
      { 'src/a.ts': 'export const pick = 1;\n', 'src/b.ts': "const pick = 'a';\npick.length;\n" },
      {},
      'the change would add errors to src/b.ts',
    ],
  ])('declines when %s', (_name, files, options, reason) => {
    expect(copy(files, options)).toEqual({ declined: reason });
  });
});

describe('planImporter', () => {
  function plan(files: MemoryFiles, symbol: string, path: string, accepts = () => true) {
    const request = { importer: 'src/use.ts', finding: finding(path, symbol) };
    return inMemory(files, (project, context) => planImporter(context, project, request), {
      accepts,
    });
  }

  const USE = [
    "import main from './main.js';",
    "export * from './other.js';",
    "import * as all from './main.js';",
    "import { Item } from './item.js';",
    "import { Item as Other } from './other.js';",
    'export const items: [Item, Other] = [1, 2];',
    'export const rest = [main, all];',
    '',
  ].join('\n');

  const FILES = {
    'src/use.ts': USE,
    'src/main.ts': 'const main = 1;\nexport default main;\n',
    'item.ts': 'export type Item = number;\n',
    'src/item.ts': 'export type Item = number;\n',
    'src/other.ts': 'export type Item = number;\n',
  };

  it('renames the kept import of a type after the folder of its module', () => {
    const planned = plan(FILES, 'Item', 'src/item.ts');

    expect(textsOf(planned)).toEqual(['Item as SrcItem', 'SrcItem']);
  });

  it('renames an import of a root module after the module itself', () => {
    const files = { ...FILES, 'src/use.ts': USE.replace("'./item.js'", "'../item.js'") };

    expect(textsOf(plan(files, 'Item', 'item.ts'))).toEqual(['Item as ItemItem', 'ItemItem']);
  });

  it('declines when the importer is not covered', () => {
    expect(plan(FILES, 'Item', 'src/item.ts', () => false)).toEqual({
      declined: 'a reference sits in a file --fix does not cover',
    });
  });

  it('leaves an importer with one import of the name', () => {
    expect(plan(FILES, 'main', 'src/main.ts')).toBeUndefined();
  });
});
