import { defineRecipes } from './recipes.mts';
import { SHARED_RECIPES } from '../recipes/shared-recipes.mts';
import { loadedEntries } from '../../languages/language-table.mts';
import { concatenated, type FixRecipe } from '../typed/fix-types.mts';

/** The recipes of every loaded language and of the shared rules. */
export function allRecipes(): readonly FixRecipe[] {
  const languageRecipes = loadedEntries().map(({ recipes }) => recipes ?? []);
  return defineRecipes(concatenated(...languageRecipes, SHARED_RECIPES));
}
