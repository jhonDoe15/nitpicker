import { describe, expect, it } from 'vitest';
import { lazyTypeScriptApi } from '../../../typescript-api/lazy-typescript-api.mts';
import { inMemory } from '../test-support/memory-project.mts';
import { lintRule } from './lint-rule.mts';
import { moduleReferences, referencesTo } from './module-references.mts';
import { projectGraph } from './project-graph.mts';

const ts = lazyTypeScriptApi();

function referencesIn(source: string) {
  const file = ts.createSourceFile('a.ts', source, ts.ScriptTarget.Latest, true);
  return moduleReferences(file).map(({ kind, specifier, literal, prefix }) => ({
    kind,
    specifier,
    literal: literal === undefined ? undefined : literal.getText(),
    prefix,
  }));
}

describe('moduleReferences', () => {
  it.each([
    ['import(`./pages/${name}.js`);', 'dynamic', undefined, './pages/'],
    ["import('./pages/' + name + '.js');", 'dynamic', undefined, './pages/'],
    ['require(name);', 'require', undefined, ''],
    ["require('./a.js');", 'require', './a.js', './a.js'],
  ])('reads %s', (source, kind, specifier, prefix) => {
    const literal = specifier === undefined ? undefined : `'${specifier}'`;

    expect(referencesIn(source)).toEqual([{ kind, specifier, literal, prefix }]);
  });

  it('reads the module an import type names', () => {
    expect(referencesIn("type A = import('./a.js').A;")).toEqual([
      { kind: 'type-import', specifier: './a.js', literal: "'./a.js'", prefix: undefined },
    ]);
  });

  it('passes over an import type that names no string', () => {
    expect(referencesIn('type A = import(Name).A;\ntype B = import(1).B;')).toEqual([]);
  });

  it('finds nothing without a file', () => {
    expect(moduleReferences(undefined)).toEqual([]);
  });
});

const FILES = {
  'src/target.ts': 'export type Value = number;\n',
  'src/use.ts':
    "declare const name: string;\nimport(name);\nexport type Alias = import('./target.js').Value;\n",
};

describe('a project read from memory', () => {
  it('lists the importers of a module', () => {
    const importers = inMemory(FILES, (project) =>
      referencesTo(project, 'src/target.ts').map(({ importer, kind }) => [importer, kind]),
    );

    expect(importers).toEqual([['src/use.ts', 'type-import']]);
  });

  it('graphs only the dependencies it can resolve', () => {
    const graph = inMemory(FILES, projectGraph);

    expect(graph.modules).toEqual([
      { source: 'src/target.ts', dependencies: [] },
      {
        source: 'src/use.ts',
        dependencies: [
          {
            resolved: 'src/target.ts',
            module: './target.js',
            dependencyTypes: ['local', 'import', 'type-only'],
          },
        ],
      },
    ]);
  });

  it('lints no file it cannot read', () => {
    const messages = inMemory(FILES, (project) =>
      lintRule(project, ['src/gone.ts'], { ruleId: 'no-forwarding-wrapper' }),
    );

    expect(messages).toEqual(new Map());
  });
});
