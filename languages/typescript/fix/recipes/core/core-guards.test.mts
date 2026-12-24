import { describe, expect, it } from 'vitest';
import { loadedPlan } from './core-recipes.mts';
import { CORE_RECIPES, type CoreFacts } from './core-recipe-facts.mts';
import { coreRuleRecipe, type CorePlan, type CoreRequest } from './core-rule-recipe.mts';
import { direct } from './expressions/useless-call.mts';
import { joined } from './expressions/useless-concat.mts';
import { merged } from './modules/duplicate-imports.mts';
import { removedBlock } from './statements/empty-static-block.mts';
import { withoutCatch } from './statements/useless-catch.mts';
import { applied, leftNote } from './test-support/apply-recipe.mts';

function facts(rule: string, options: readonly unknown[] = []): CoreFacts {
  return { rule, options, safety: 'safe', presets: ['typescript'], module: 'm', name: 'n' };
}

describe('a core recipe handed a report on another node', () => {
  it.each<[string, (request: CoreRequest) => CorePlan, string]>([
    ['the static block plan', removedBlock, 'the empty block is not a static block'],
    ['the concat plan', joined, 'a side is not a plain string or a template without expressions'],
    ['the catch plan', withoutCatch, 'the reported code is not a try statement'],
    ['the import plan', merged, 'the earlier import of the module was not found'],
  ])('is declined by %s', (_name, plan, reason) => {
    const recipe = coreRuleRecipe(facts('no-undef'), plan);

    expect(applied(recipe, 'missing;\n')).toEqual({
      text: 'missing;\n',
      notes: [leftNote(1, 'no-undef', reason)],
    });
  });

  it('is declined by the catch plan for a try with no catch clause', () => {
    const recipe = coreRuleRecipe(facts('no-restricted-syntax', ['TryStatement']), withoutCatch);

    expect(applied(recipe, 'try {\n} finally {\n}\n').notes).toEqual([
      leftNote(1, 'no-restricted-syntax', 'the reported code is not a try statement'),
    ]);
  });
});

describe('the call plan handed a report on a call it cannot rewrite', () => {
  it('declines an apply whose arguments are not an array literal', () => {
    const recipe = coreRuleRecipe(facts('no-restricted-syntax', ['CallExpression']), direct);

    expect(applied(recipe, 'run.apply(undefined, values);\n').notes).toEqual([
      leftNote(
        1,
        'no-restricted-syntax',
        'the arguments are not an array literal, or a comment sits in the call',
      ),
    ]);
  });
});

describe('a report whose code cannot be found', () => {
  it.each([
    ['has no end', facts('eol-last'), 'const a = 1;'],
    [
      'sits outside the program',
      facts('no-multiple-empty-lines', [{ max: 0, maxBOF: 0 }]),
      '\n\nconst a = 1;\n',
    ],
  ])('is left with a note when it %s', (_name, rule, text) => {
    const recipe = coreRuleRecipe(rule, () => ({ edits: [] }));

    expect(applied(recipe, text)).toEqual({
      text,
      notes: [leftNote(1, rule.rule, 'the reported code could not be parsed')],
    });
  });
});

describe('loadedPlan', () => {
  it('rejects a recipe its module does not export', () => {
    expect(() => loadedPlan({ ...CORE_RECIPES.uselessCall, name: 'missing' })).toThrow(
      new TypeError('expressions/useless-call has no recipe missing'),
    );
  });
});
