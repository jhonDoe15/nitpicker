import { Parser } from 'web-tree-sitter';
import { extractionRecipe } from '../../extraction-recipe.mts';
import {
  extractionResult,
  grammarsFor,
} from '../../../../../adapters/near-duplicates/batches/tree-request.mts';
import { present } from '../../../../../adapters/near-duplicates/tree/nodes.mts';
import type { RecipePlan, RecipeSource } from '../../../../../../../core/fix/typed/fix-types.mts';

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

export const javaExtractInProcess = extractionRecipe(
  { id: 'java-extract-near-duplicate', mode: 'whole' },
  read,
);

export const javaPartialInProcess = extractionRecipe(
  { id: 'java-extract-partial-run', mode: 'partial' },
  read,
);

export function plannedNotes(files: readonly RecipeSource[]): unknown[] {
  const { fixes, notes = [] } = javaExtractInProcess.plan({ files, projectRoot: '/nonexistent' });
  return [fixes.length, notes.map((note) => note.split('near-duplicate: ').at(-1))];
}
