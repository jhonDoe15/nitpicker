import { Parser } from 'web-tree-sitter';
import { extractionRecipe } from '../../extraction-recipe.mts';
import {
  extractionResult,
  grammarsFor,
} from '../../../../../adapters/near-duplicates/batches/tree-request.mts';
import { present } from '../../../../../adapters/near-duplicates/tree/nodes.mts';
import type {
  FixRecipe,
  RecipePlan,
  RecipeSource,
} from '../../../../../../../core/fix/typed/fix-types.mts';

type JavaRecipes = {
  readonly javaExtractInProcess: FixRecipe;
  readonly javaPartialInProcess: FixRecipe;
  readonly plannedNotes: (files: readonly RecipeSource[]) => unknown[];
};

export async function javaRecipes(): Promise<JavaRecipes> {
  await Parser.init();
  const grammars = await grammarsFor([]);
  function read(
    projectRoot: string | undefined,
    texts: Readonly<Record<string, string>>,
    mode: string,
  ): RecipePlan {
    const request = { root: present(projectRoot), files: Object.keys(texts), texts, mode };
    return extractionResult(request, texts, grammars);
  }
  const javaExtractInProcess = extractionRecipe(
    { id: 'java-extract-near-duplicate', mode: 'whole' },
    read,
  );
  function plannedNotes(files: readonly RecipeSource[]): unknown[] {
    const plan = javaExtractInProcess.plan({ files, projectRoot: '/nonexistent' });
    const { fixes, notes = [] } = plan;
    return [fixes.length, notes.map((note) => note.split('near-duplicate: ').at(-1))];
  }
  return {
    javaExtractInProcess,
    javaPartialInProcess: extractionRecipe(
      { id: 'java-extract-partial-run', mode: 'partial' },
      read,
    ),
    plannedNotes,
  };
}
