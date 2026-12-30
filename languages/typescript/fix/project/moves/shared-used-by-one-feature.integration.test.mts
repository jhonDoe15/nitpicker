import { describe, expect, it } from 'vitest';
import { analyzeFixedSources } from '../test-support/analyze-fixed-sources.mts';
import { useFixtureProjects } from '../test-support/fixture-project.mts';
import type { FixedProject } from '../test-support/fixture-project.mts';
import { projectGraph } from '../model/project-graph.mts';
import { graphFindings } from '../../../adapters/dependency-graph/engine-graph/graph-findings.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { sharedUsedByOneFeatureRecipe as recipe } from './shared-used-by-one-feature.mts';

const projects = useFixtureProjects();
const RULE = 'coupling/shared-used-by-one-feature';
const BILLING = 'src/main/features/billing';
const SHARED = 'src/main/shared';

function remaining(result: FixedProject) {
  const found = analyzeFixedSources(result, (project) =>
    graphFindings(projectGraph(project), { projectRoot: result.projectRoot }, 'coupling'),
  );
  return found.filter((finding) => fieldOf(finding, 'rule') === 'shared-used-by-one-feature');
}

describe('sharedUsedByOneFeatureRecipe', () => {
  it('is a review recipe of project scope for the coupling rule', () => {
    expect([recipe.safety, recipe.scope, recipe.rules]).toEqual([
      'review',
      'project',
      [{ tool: 'coupling', rule: 'shared-used-by-one-feature' }],
    ]);
  });

  it('moves the module into the one feature that uses it and rewrites the imports', () => {
    const result = projects.fix(
      {
        [`${SHARED}/format-price.ts`]: 'export const formatPrice = (n: number) => n;\n',
        [`${BILLING}/index.ts`]:
          "import { formatPrice } from '../../shared/format-price.js';\nexport const total = formatPrice(1);\n",
        [`${BILLING}/domain/totals.ts`]:
          "import { formatPrice } from '../../../shared/format-price.js';\nexport const t = formatPrice(2);\n",
      },
      { recipe, rule: RULE, changed: [`${SHARED}/format-price.ts`] },
    );
    expect(result.tree[`${SHARED}/format-price.ts`]).toBeUndefined();
    expect(result.tree[`${BILLING}/format-price.ts`]).toMatchInlineSnapshot(`
      "export const formatPrice = (n: number) => n;
      "
    `);
    expect(result.tree[`${BILLING}/index.ts`]).toMatchInlineSnapshot(`
      "import { formatPrice } from './format-price.js';
      export const total = formatPrice(1);
      "
    `);
    expect(result.tree[`${BILLING}/domain/totals.ts`]).toMatchInlineSnapshot(`
      "import { formatPrice } from '../format-price.js';
      export const t = formatPrice(2);
      "
    `);
    expect(remaining(result)).toEqual([]);
  });

  it('declines when the feature already has a file of that name', () => {
    const files = {
      [`${SHARED}/format-price.ts`]: 'export const a = 1;\n',
      [`${BILLING}/format-price.ts`]: 'export const b = 1;\n',
      [`${BILLING}/index.ts`]:
        "import { a } from '../../shared/format-price.js';\nexport const c = a;\n",
    };
    const result = projects.fix(files, {
      recipe,
      rule: RULE,
      changed: [`${SHARED}/format-price.ts`],
    });
    expect(result.tree[`${SHARED}/format-price.ts`]).toBe(files[`${SHARED}/format-price.ts`]);
    expect(result.notes).toMatchInlineSnapshot(`
      [
        "--fix left src/main/shared/format-price.ts:1 shared-used-by-one-feature: src/main/features/billing/format-price.ts is taken",
      ]
    `);
  });

  it('declines when another shared module imports it', () => {
    const files = {
      [`${SHARED}/leaf.ts`]: 'export const leaf = 1;\n',
      [`${SHARED}/helper.ts`]: "import { leaf } from './leaf.js';\nexport const helper = leaf;\n",
      [`${BILLING}/index.ts`]:
        "import { helper } from '../../shared/helper.js';\nexport const c = helper;\n",
    };
    const result = projects.fix(files, { recipe, rule: RULE, changed: [`${SHARED}/leaf.ts`] });
    expect(result.tree[`${SHARED}/leaf.ts`]).toBe(files[`${SHARED}/leaf.ts`]);
    expect(result.notes).toMatchInlineSnapshot(`
      [
        "--fix left src/main/shared/leaf.ts:1 shared-used-by-one-feature: src/main/shared/helper.ts outside src/main/features/billing/ imports it",
      ]
    `);
  });
});
