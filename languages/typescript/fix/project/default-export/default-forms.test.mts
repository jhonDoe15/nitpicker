import { describe, expect, it } from 'vitest';
import { type FixedProject, useFixtureProjects } from '../test-support/fixture-project.mts';
import { noDefaultExportRecipe as recipe } from './no-default-export.mts';

const projects = useFixtureProjects();
const RULE = 'eslint/nitpicker/no-default-export';

function fix(files: Record<string, string>, changed: string[]): FixedProject {
  return projects.fix(files, { recipe, rule: RULE, changed });
}

describe('noDefaultExportRecipe on each form of default export', () => {
  it.each([
    ['a named class', 'src/thing.ts', 'export default class Thing {}\n', 'export class Thing {}\n'],
    [
      'an anonymous class',
      'src/user-store.ts',
      'export default class {}\n',
      'export class UserStore {}\n',
    ],
    [
      'an anonymous generator',
      'src/count-up.ts',
      'export default function* () {\n  yield 1;\n}\n',
      'export function* countUp() {\n  yield 1;\n}\n',
    ],
    [
      'an interface',
      'src/shape.ts',
      'export default interface Shape {\n  side: number;\n}\n',
      'export interface Shape {\n  side: number;\n}\n',
    ],
    [
      'an identifier',
      'src/limit.ts',
      'const limit = 1;\nexport default limit;\n',
      'const limit = 1;\nexport { limit };\n',
    ],
    [
      'a specifier',
      'src/limit.ts',
      'const limit = 1;\nexport { limit as default };\n',
      'const limit = 1;\nexport { limit };\n',
    ],
    [
      'an expression in an index file',
      'src/retry-policy/index.ts',
      'export default { retries: 3 };\n',
      'export const retryPolicy = { retries: 3 };\n',
    ],
  ])('names %s', (_form, file, source, fixed) => {
    expect(fix({ [file]: source }, [file]).tree[file]).toBe(fixed);
  });

  it.each([
    ['the file name is a reserved word', 'src/new.ts', 'export default { retries: 3 };\n'],
    ['the file name is not an identifier', 'src/2fa.ts', 'export default function () {}\n'],
    [
      'the derived name is already used',
      'src/limit.ts',
      'export default function () {\n  const limit = 1;\n  return limit;\n}\n',
    ],
    [
      'a specifier re-exports another module',
      'src/barrel.ts',
      "export { default } from './a.js';\n",
    ],
  ])('declines when %s', (_reason, file, source) => {
    const result = fix({ 'src/a.ts': 'export default 1;\n', [file]: source }, [file]);

    expect(result.tree[file]).toBe(source);
    expect(result.notes).toStrictEqual([
      `--fix left ${file}:1 no-default-export: the default export has no name to give it`,
    ]);
  });

  it('leaves an export assignment in the CommonJS form alone', () => {
    const files = { 'src/legacy.ts': 'const a = 1;\nexport = a;\n' };

    expect(fix(files, ['src/legacy.ts']).tree).toMatchObject(files);
  });

  it('keeps type-only imports, namespace types and unrelated imports as they are', () => {
    const result = fix(
      {
        'src/shape.ts': 'export default interface Shape {\n  side: number;\n}\n',
        'src/use.ts': [
          "import type Shape from './shape.js';",
          "import type * as shapes from './shape.js';",
          "import './shape.js';",
          "export { other } from './other.js';",
          'export const sides = (a: Shape, b: shapes.default) => a.side + b.side;',
          '',
        ].join('\n'),
        'src/other.ts': 'export const other = 1;\n',
      },
      ['src/shape.ts'],
    );

    expect(result.tree['src/use.ts']).toMatchInlineSnapshot(`
      "import type { Shape } from './shape.js';
      import type * as shapes from './shape.js';
      import './shape.js';
      export { other } from './other.js';
      export const sides = (a: Shape, b: shapes.Shape) => a.side + b.side;
      "
    `);
  });

  it('declines a default imported beside a namespace', () => {
    const files = {
      'src/limit.ts': 'const limit = 1;\nexport default limit;\n',
      'src/use.ts':
        "import max, * as all from './limit.js';\nexport const both = max + all.default;\n",
    };
    const result = fix(files, ['src/limit.ts']);

    expect(result.tree).toMatchObject(files);
    expect(result.notes).toStrictEqual([
      '--fix left src/limit.ts:2 no-default-export: src/use.ts imports the default and a namespace in one statement',
    ]);
  });

  it('declines when a namespace of the module is passed on whole', () => {
    const files = {
      'src/limit.ts': 'const limit = 1;\nexport default limit;\n',
      'src/use.ts': "import * as all from './limit.js';\nexport const kept = [all];\n",
    };
    const result = fix(files, ['src/limit.ts']);

    expect(result.tree).toMatchObject(files);
    expect(result.notes).toMatchInlineSnapshot(`
      [
        "--fix left src/limit.ts:2 no-default-export: src/use.ts passes the namespace import around",
      ]
    `);
  });
});
