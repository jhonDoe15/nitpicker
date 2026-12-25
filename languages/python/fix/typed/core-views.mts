import { defineRecipes as untypedDefineRecipes } from '../../../../core/fix/engine/recipes.mts';
import type { FileRecipe, ProjectRecipe, ScriptRecipe } from './fix-types.mts';

type Recipe = FileRecipe | ProjectRecipe | ScriptRecipe;

export function defineRecipes(recipes: readonly Recipe[]): readonly Recipe[] {
  untypedDefineRecipes(recipes);
  return Object.freeze([...recipes]);
}
