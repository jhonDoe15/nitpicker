import { TYPESCRIPT_RECIPES } from './fix/recipes/typescript-recipes.mts';
import { typescriptRuleEntries } from './reference/index.mts';
import { liveEslintInventory, writeEslintInventory } from './reference/eslint-inventory.mts';

export const reference = {
  ruleEntries: typescriptRuleEntries,
  recipes: TYPESCRIPT_RECIPES,
  eslintInventory: { live: liveEslintInventory, write: writeEslintInventory },
};
