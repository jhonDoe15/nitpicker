import { defineRecipes } from './recipes.mts';
import { SHARED_RECIPES } from '../recipes/shared-recipes.mts';
import { TYPESCRIPT_RECIPES } from '../../../languages/typescript/fix/recipes/typescript-recipes.mts';
import { loadedEntries } from '../../languages/language-table.mts';
import { concatenated, type FixRecipe } from '../typed/fix-types.mts';

/** The recipes of TypeScript, the shared rules and every loaded language. */
export function allRecipes(): readonly FixRecipe[] {
  const languageRecipes = loadedEntries().map(({ recipes }) => recipes ?? []);
  return defineRecipes(concatenated(...languageRecipes, TYPESCRIPT_RECIPES, SHARED_RECIPES));
}
