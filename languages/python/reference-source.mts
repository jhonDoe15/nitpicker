import { PYTHON_RECIPES } from './fix/recipes/python-recipes.mts';
import { pythonRuleEntries } from './reference/index.mts';
import { readRuffSnapshot, RUFF_RULES_FILE } from './reference/ruff-entries.mts';
import {
  installedRuffRules,
  isOlderVersion,
  withSelectedNewerRules,
} from './reference/ruff-selection.mts';

export const reference = {
  ruleEntries: pythonRuleEntries,
  recipes: PYTHON_RECIPES,
  ruff: {
    installedRules: installedRuffRules,
    isOlderVersion,
    readSnapshot: readRuffSnapshot,
    rulesFile: RUFF_RULES_FILE,
    withSelectedNewerRules,
  },
};
