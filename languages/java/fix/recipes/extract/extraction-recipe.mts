import { readJavaExtractions as untypedReadJavaExtractions } from '../../../adapters/near-duplicates/jvm-trees.mts';
import type { FixFile, FixRecipe, RecipePlan } from '../../../../../core/fix/typed/fix-types.mts';
import { exceptedOf, GENERATED, type Excepted } from '../logic/tree-fix-recipe.mts';

type Extraction = { readonly id: string; readonly mode: 'whole' | 'partial' };

export type ReadExtractions = (
  projectRoot: string | undefined,
  texts: Readonly<Record<string, string>>,
  mode: string,
) => RecipePlan;

const readJavaExtractions: ReadExtractions = untypedReadJavaExtractions;

const JVM_FILE = /\.(?:java|kt)$/u;
const NOT_MAIN_SOURCE_SET = /(?:^|\/)src\/(?!main\/)[^/]+\//u;
const RULE = 'near-duplicate';

function eligible({ path: name }: FixFile, isExcepted: Excepted): boolean {
  return (
    JVM_FILE.test(name) &&
    !NOT_MAIN_SOURCE_SET.test(name) &&
    !GENERATED.test(name) &&
    !isExcepted(RULE, name)
  );
}

export function extractionRecipe(
  { id, mode }: Extraction,
  read: ReadExtractions = readJavaExtractions,
): FixRecipe {
  return {
    id,
    rules: [{ tool: 'structure', rule: RULE }],
    presets: ['java', 'kotlin'],
    scope: mode === 'whole' ? 'project' : 'file',
    safety: 'review',
    accepts(name) {
      return mode === 'whole' && JVM_FILE.test(name);
    },
    plan({ files, projectRoot, inputs }) {
      const isExcepted = exceptedOf(inputs);
      const texts = Object.fromEntries(
        files
          .filter((file) => eligible(file, isExcepted))
          .map(({ path: name, text }) => [name, text]),
      );
      return read(projectRoot, texts, mode);
    },
  };
}
