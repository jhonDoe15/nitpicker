import { describe, expect, it } from 'vitest';
import { resolveLayoutFor } from '../../../preset/layout.mts';
import { useFixtureProjects } from '../test-support/fixture-project.mts';
import { testOnlyExportRecipe as recipe } from './test-only-export.mts';

const projects = useFixtureProjects();
const RULE = 'dead-code/test-only-export';
const CHANGED = ['src/kit.ts'];

const SCAFFOLD = { 'package.json': expect.any(String), 'tsconfig.json': expect.any(String) };

describe('testOnlyExportRecipe on each kind of declaration', () => {
  it('moves classes, types, interfaces and constants with the imports they use', () => {
    const result = projects.fix(
      {
        'node_modules/kit-lib/package.json': '{"name":"kit-lib","types":"index.d.ts"}',
        'node_modules/kit-lib/index.d.ts': 'export declare const base: number;\n',
        'src/money.ts': 'export default 1;\nexport const unit = 2;\nexport const unused = 3;\n',
        'src/kit.ts': [
          "import one from './money.js';",
          "import * as money from './money.js';",
          "import { base } from 'kit-lib';",
          "import { unused } from './money.js';",
          "import './money.js';",
          'export class Fake {',
          '  value = one + money.unit + base;',
          '}',
          'export type Id = string;',
          'export interface Row {',
          '  id: number;',
          '}',
          'export const rows: number[] = [];',
          'export const size = base;',
          'export const kept = unused;',
          '',
        ].join('\n'),
        'src/app.ts': "import { kept } from './kit.js';\nexport const x = kept;\n",
        'test/kit.test.ts': [
          "import { Fake, rows, size, type Id, type Row } from '../src/kit.js';",
          'export const row: Row = { id: size };',
          'export const t: [Fake, number[], Id] = [new Fake(), rows, "a"];',
          '',
        ].join('\n'),
      },
      { recipe, rule: RULE, changed: CHANGED },
    );

    expect(result.notes).toStrictEqual([]);
    expect(result.tree['test/test-support/kit.ts']).toMatchInlineSnapshot(`
      "import one from '../../src/money.js';
      import * as money from '../../src/money.js';
      import { base } from 'kit-lib';
      export class Fake {
        value = one + money.unit + base;
      }

      export type Id = string;

      export interface Row {
        id: number;
      }

      export const rows: number[] = [];

      export const size = base;
      "
    `);
    expect(result.tree['src/kit.ts']).toMatchInlineSnapshot(`
      "import one from './money.js';
      import * as money from './money.js';
      import { base } from 'kit-lib';
      import { unused } from './money.js';
      import './money.js';
      export const kept = unused;
      "
    `);
  });

  it('puts the support file beside the source when tests sit beside it', () => {
    const result = projects.fix(
      {
        'src/kit.ts': 'export const real = 1;\nexport const fake = 2;\n',
        'src/app.ts': "import { real } from './kit.js';\nexport const x = real;\n",
        'src/kit.test.ts': "import { fake } from './kit.js';\nexport const t = fake;\n",
      },
      {
        recipe,
        rule: RULE,
        changed: CHANGED,
        inputs: { layout: resolveLayoutFor({ layout: { colocatedTests: true } }) },
      },
    );

    expect(result.tree['src/test-support/kit.ts']).toBe('export const fake = 2;\n');
  });

  it('declines when the support file is already taken', () => {
    const files = {
      'src/kit.ts': 'export const fake = 2;\n',
      'test/test-support/kit.ts': 'export const other = 1;\n',
      'test/kit.test.ts': "import { fake } from '../src/kit.js';\nexport const t = fake;\n",
    };
    const result = projects.fix(files, { recipe, rule: RULE, changed: CHANGED });

    expect(result.tree).toStrictEqual({ ...SCAFFOLD, ...files });
    expect(result.notes).toStrictEqual([
      '--fix left src/kit.ts:1 test-only-export: test/test-support/kit.ts is taken or outside the files --fix covers',
    ]);
  });

  it.each([
    [
      'a published package',
      { 'package.json': '{"name":"kit","type":"module","exports":"./src/kit.ts"}' },
      {},
    ],
    ['an excepted file', {}, { isExcepted: () => true }],
  ])('leaves a test-only export of %s alone', (_case, extra, inputs) => {
    const files = {
      'src/kit.ts': 'export const fake = 2;\n',
      'test/kit.test.ts': "import { fake } from '../src/kit.js';\nexport const t = fake;\n",
      ...extra,
    };
    const result = projects.fix(files, { recipe, rule: RULE, changed: CHANGED, inputs });

    expect(result.tree).toStrictEqual({ ...SCAFFOLD, ...files });
    expect(result.notes).toStrictEqual([]);
  });
});
