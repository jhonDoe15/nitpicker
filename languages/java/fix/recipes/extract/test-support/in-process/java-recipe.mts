import { Parser } from 'web-tree-sitter';
import { extractionRecipe } from '../../extraction-recipe.mts';
import {
  extractionResult,
  grammarsFor,
} from '../../../../../adapters/near-duplicates/batches/tree-request.mts';
import { present } from '../../../../../adapters/near-duplicates/tree/nodes.mts';
import type { FixRecipe, RecipePlan } from '../../../../../../../core/fix/typed/fix-types.mts';

type Grammars = Awaited<ReturnType<typeof grammarsFor>>;

function recipeOf(grammars: Grammars, id: string, mode: 'whole' | 'partial') {
  function read(
    projectRoot: string | undefined,
    texts: Readonly<Record<string, string>>,
    requested: string,
  ): RecipePlan {
    const request = {
      root: present(projectRoot),
      files: Object.keys(texts),
      texts,
      mode: requested,
    };
    return extractionResult(request, texts, grammars);
  }
  return extractionRecipe({ id, mode }, read);
}

async function loadedRecipe(id: string, mode: 'whole' | 'partial') {
  await Parser.init();
  return recipeOf(await grammarsFor([]), id, mode);
}

export function javaExtractRecipe(): Promise<FixRecipe> {
  return loadedRecipe('java-extract-near-duplicate', 'whole');
}

export function javaPartialRecipe(): Promise<FixRecipe> {
  return loadedRecipe('java-extract-partial-run', 'partial');
}
