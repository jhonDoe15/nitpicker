import { errorProneRecipes } from './fix/errorprone/recipes/error-prone-recipes.mts';
import { JVM_RECIPES } from './fix/recipes/jvm-recipes.mts';
import { jvmRuleEntries } from './reference/index.mts';
import {
  liveToolText,
  pinnedToolTextVersion,
  readToolText,
  TOOL_TEXT_TOOLS,
  toolTextFile,
} from './reference/tool-text/tool-text.mts';

export const reference = {
  ruleEntries: jvmRuleEntries,
  recipes: [...JVM_RECIPES, ...errorProneRecipes(new Map())],
  toolText: {
    live: liveToolText,
    pinnedVersion: pinnedToolTextVersion,
    read: (tool: string): unknown => readToolText(tool),
    tools: TOOL_TEXT_TOOLS,
    file: toolTextFile,
  },
};
