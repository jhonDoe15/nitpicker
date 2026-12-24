import { describe, expect, it } from 'vitest';
import { useFixtureProjects } from '../test-support/fixture-project.mts';
import { fixLeavingFileUnchanged } from '../test-support/unchanged-fix.mts';
import { testOnlyExportRecipe as recipe } from './test-only-export.mts';

const projects = useFixtureProjects();
const RULE = 'dead-code/test-only-export';

describe('testOnlyExportRecipe', () => {
  it('is a review recipe of project scope for the dead-code rule', () => {
    const { safety, scope, rules } = recipe;
    expect({ safety, scope, rules }).toEqual({
      safety: 'review',
      scope: 'project',
      rules: [{ tool: 'dead-code', rule: 'test-only-export' }],
    });
  });

  it('moves an export only tests import into test support and repoints the tests', () => {
    const result = projects.fix(
      {
        'src/prices.ts':
          "import type { Money } from './money.js';\nexport const price = (m: Money) => m;\nexport function makeFixture(): Money {\n  return 1;\n}\n",
        'src/money.ts': 'export type Money = number;\n',
        'src/app.ts': "import { price } from './prices.js';\nexport const x = price(1);\n",
        'test/prices.test.ts':
          "import { makeFixture, price } from '../src/prices.js';\nexport const t = [makeFixture(), price(1)];\n",
      },
      { recipe, rule: RULE, changed: ['src/prices.ts'] },
    );
    expect(result.tree['src/prices.ts']).toBe(
      "import type { Money } from './money.js';\nexport const price = (m: Money) => m;\n",
    );
    expect(result.tree['test/test-support/prices.ts']).toBe(
      "import type { Money } from '../../src/money.js';\nexport function makeFixture(): Money {\n  return 1;\n}\n",
    );
    expect(result.tree['test/prices.test.ts']).toBe(
      "import { price } from '../src/prices.js';\nimport { makeFixture } from './test-support/prices.js';\nexport const t = [makeFixture(), price(1)];\n",
    );
  });

  it.each([
    {
      reason: 'its relative import cannot be followed',
      source:
        "import logo from './logo.svg';\nexport function makeFixture() {\n  return logo;\n}\n",
      test: "import { makeFixture } from '../src/prices.js';\nexport const t = makeFixture();\n",
      note: '2 test-only-export: the change would add errors to test/test-support/prices.ts',
    },
    {
      reason: 'the module uses the export itself',
      source: 'export function helper() {\n  return 1;\n}\nexport const price = helper() + 1;\n',
      test: "import { helper } from '../src/prices.js';\nexport const t = helper();\n",
      note: '1 test-only-export: helper is also used inside src/prices.ts',
    },
  ])('declines when $reason', ({ source, test, note }) => {
    const result = fixLeavingFileUnchanged(
      projects,
      { 'src/prices.ts': source, 'test/prices.test.ts': test },
      { recipe, rule: RULE, changed: ['src/prices.ts'] },
      'src/prices.ts',
    );
    expect(result.notes).toEqual([`--fix left src/prices.ts:${note}`]);
  });

  it('leaves an export that production code imports', () => {
    const files = {
      'src/prices.ts': 'export const price = 1;\n',
      'src/app.ts': "import { price } from './prices.js';\nexport const x = price;\n",
      'test/prices.test.ts': "import { price } from '../src/prices.js';\nexport const t = price;\n",
    };
    const result = projects.fix(files, { recipe, rule: RULE, changed: ['src/prices.ts'] });
    expect(result.tree['src/prices.ts']).toBe(files['src/prices.ts']);
  });
});
