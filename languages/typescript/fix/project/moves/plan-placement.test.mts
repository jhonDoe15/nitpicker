import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { resolveLayoutFor } from '../../../preset/layout.mts';
import { memoryContext } from '../test-support/memory-project.mts';
import { answered } from '../test-support/memory-project.mts';
import type { FixLayout } from '../typed/project-types.mts';
import { fileNameCasingRecipe, planMessage } from './file-name-casing.mts';
import { helperOptions, helperTarget, integrationTarget, testRootOf } from './test-placement.mts';

const scratchTree = scratchTrees('nitpicker-placement-');

function contextWith(layout: Partial<FixLayout>) {
  return memoryContext({}, { inputs: { layout: { ...resolveLayoutFor(), ...layout } } });
}

describe('the places for test helpers', () => {
  it('stay next to the file in a colocated layout', () => {
    const context = contextWith({ colocatedTests: true });

    expect(helperOptions(context)).toEqual({ colocated: true });
    expect(helperTarget(context, 'src/a/helper.ts')).toBe('src/a/test-support/helper.ts');
  });

  it('have no test root where the layout names none', () => {
    expect(testRootOf(contextWith({ testRoots: [] }))).toBe('');
  });

  it('move a test outside the unit folder under the integration folder', () => {
    expect(integrationTarget(contextWith({}), 'src/a/__tests__/b.test.ts')).toBe(
      'test/integration/a/b.test.ts',
    );
  });
});

describe('the file name plan', () => {
  const DECLINED = { declined: 'the name has no form in the expected casing' };

  it.each(['something else', 'File name "a" is not unheard-of, rename it'])(
    'declines %j',
    (message) => {
      expect(answered(planMessage, {}, { name: 'src/a.ts', message })).toEqual(DECLINED);
    },
  );

  it('checks a test file too', () => {
    const files = { 'tests/myThing.test.ts': '' };
    const plan = fileNameCasingRecipe.plan(
      memoryContext(files, { projectRoot: scratchTree(files) }),
    );

    expect(plan.fixes.map(({ finding }) => finding.path)).toEqual(['tests/myThing.test.ts']);
  });
});
