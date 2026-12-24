import { Parser } from 'web-tree-sitter';
import { extractionRecipe } from '../../extraction-recipe.mts';
import { javaExtractions } from '../../../../../adapters/near-duplicates/extract/file-extractions.mts';
import { present } from '../../../../../adapters/near-duplicates/tree/nodes.mts';
import { loadGrammar } from '../../../../../../../core/tooling/tree-sitter/grammar/load-grammar.mts';
import type { RecipePlan } from '../../../../../../../core/fix/typed/fix-types.mts';

await Parser.init();
const parser = new Parser();
parser.setLanguage(await loadGrammar('java'));

function read(
  projectRoot: string | undefined,
  texts: Readonly<Record<string, string>>,
  mode: string,
): RecipePlan {
  const sources = Object.entries(texts).map(([file, text]) => ({
    file,
    text,
    tree: present(parser.parse(text)),
  }));
  try {
    return javaExtractions(
      sources.map(({ file, text, tree }) => ({ file, text, rootNode: tree.rootNode })),
      { mode, root: present(projectRoot), parse: (text) => parser.parse(text) },
    );
  } finally {
    for (const { tree } of sources) {
      tree.delete();
    }
  }
}

export const javaExtractInProcess = extractionRecipe(
  { id: 'java-extract-near-duplicate', mode: 'whole' },
  read,
);
