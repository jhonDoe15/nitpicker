import path from 'node:path';
import ts from 'typescript';
import { describe, expect, it } from 'vitest';
import { useTemporaryProjects } from '../../test-support/temporary-projects.mts';
import { type FileFacts, fileFacts, resolveBase } from './class-links.mts';
import { type ClassMeasure, measureClasses } from './class-measures.mts';

const { projectWith } = useTemporaryProjects('nitpicker-class-links-', { resolveSymlinks: true });

function parsed(file: string, text: string) {
  const sourceFile = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true);
  const measures = measureClasses(sourceFile, [file, file]);
  return { measures, facts: fileFacts(sourceFile, measures) };
}

function baseOf(files: Record<string, string>): string | undefined {
  const root = projectWith(files);
  const measures: ClassMeasure[] = [];
  const facts = new Map<string, FileFacts>();
  for (const [name, text] of Object.entries(files)) {
    const file = path.join(root, name);
    const read = parsed(file, text);
    measures.push(...read.measures);
    facts.set(file, read.facts);
  }
  const child = measures.find(({ name }) => name === 'Child');
  const base = child === undefined ? undefined : resolveBase(child, (file) => facts.get(file));
  return base === undefined ? undefined : `${path.basename(base.source)}:${base.name}`;
}

describe('the facts of a file for following a base class', () => {
  it('lists what each statement imports and exports', () => {
    const { facts } = parsed(
      '/src/a.ts',
      [
        "import './setup';",
        "import Fallback, * as space from './one';",
        "import { a as b } from './two';",
        "export * as all from './three';",
        "export * from './four';",
        "export { c, d as e } from './five';",
        'const local = 1;',
        'export { local };',
        'export default class Main {}',
        'export const { x } = source, y = 1;',
        'export function f() {}',
        'export default Fallback;',
        'declare module "m" {}',
        'run();',
        'const Anonymous = [class {}];',
      ].join('\n'),
    );

    expect([...facts.imports]).toEqual([
      ['space', { specifier: './one', imported: '*' }],
      ['Fallback', { specifier: './one', imported: 'default' }],
      ['b', { specifier: './two', imported: 'a' }],
    ]);
    expect([...facts.exports]).toEqual([
      ['c', { kind: 'from', specifier: './five', name: 'c' }],
      ['e', { kind: 'from', specifier: './five', name: 'd' }],
      ['local', { kind: 'local', name: 'local' }],
      ['default', { kind: 'local', name: 'Fallback' }],
      ['y', { kind: 'local', name: 'y' }],
    ]);
    expect(facts.stars).toEqual(['./four']);
    expect([...facts.classes.keys()]).toEqual(['Main']);
  });
});

describe('the base class a class extends', () => {
  const base = 'export class Base {}\n';

  it.each([
    ['a named import', "import { Base } from './base';\nclass Child extends Base {}\n", base],
    [
      'a namespace import',
      "import * as space from './base';\nclass Child extends space.Base {}\n",
      base,
    ],
    [
      'a default import',
      "import Base from './base';\nclass Child extends Base {}\n",
      'export default class Base {}\n',
    ],
    [
      'a re-export',
      "import { Base } from './index';\nclass Child extends Base {}\n",
      'export class Base {}\n',
    ],
  ])('follows %s', (_name, child, declaration) => {
    expect(
      baseOf({
        'child.ts': child,
        'base.ts': declaration,
        'index.ts': "export { Base } from './base';\n",
      }),
    ).toBe('base.ts:Base');
  });

  it('follows a star re-export', () => {
    expect(
      baseOf({
        'child.ts': "import { Base } from './index';\nclass Child extends Base {}\n",
        'base.ts': base,
        'index.ts': "export * from './missing';\nexport * from './base';\n",
      }),
    ).toBe('base.ts:Base');
  });

  it.each([
    ['nothing', 'class Child {}\n'],
    ['a name nothing declares', 'class Child extends Other {}\n'],
    ['a member of a local name', 'const space = {};\nclass Child extends space.Base {}\n'],
    ['an import that does not resolve', "import { B } from './no';\nclass Child extends B {}\n"],
    [
      'a member of a named import',
      "import { space } from './loop';\nclass Child extends space.Base {}\n",
    ],
    ['a star cycle', "import { B } from './loop';\nclass Child extends B {}\n"],
    ['a whole namespace', "import * as space from './loop';\nclass Child extends space {}\n"],
  ])('finds none for %s', (_name, child) => {
    expect(baseOf({ 'child.ts': child, 'loop.ts': "export * from './loop';\n" })).toBeUndefined();
  });
});
