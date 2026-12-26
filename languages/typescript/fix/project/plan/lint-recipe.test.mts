import { describe, expect, it } from 'vitest';
import { memoryContext } from '../test-support/memory-project.mts';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import type { Planned } from '../typed/project-types.mts';
import { lintRecipe } from './lint-recipe.mts';

const scratchTree = scratchTrees('nitpicker-lint-recipe-');

const WRAPPER =
  'declare function target(a: number): number;\nexport function run(a: number) {\n  return target(a);\n}\n';

function planned(answer: Planned | undefined, names: readonly string[]) {
  const recipe = lintRecipe({
    id: 'typescript-sample',
    ruleId: 'no-forwarding-wrapper',
    exclusive: true,
    typed: true,
    scopeOf: () => () => true,
    planMessage: () => answer,
  });
  const files = Object.fromEntries(names.map((name) => [name, WRAPPER]));
  return recipe.plan(memoryContext(files, { projectRoot: scratchTree(files) }));
}

describe('lintRecipe', () => {
  it('says nothing about a finding the recipe does not handle', () => {
    expect(planned(undefined, ['src/a.ts'])).toEqual({ fixes: [], notes: [] });
  });

  it('keeps one fix of those that touch the same file', () => {
    const edits = [{ type: 'move', from: 'src/a.ts', to: 'src/c.ts' }];

    expect(
      planned({ edits }, ['src/a.ts', 'src/b.ts']).fixes.map(({ finding }) => finding),
    ).toEqual([
      { tool: 'eslint', rule: 'nitpicker/no-forwarding-wrapper', path: 'src/a.ts', line: 2 },
    ]);
  });
});
