import { existsSync, readFileSync } from 'node:fs';
import { containedPath } from '../../../../../core/fix/tool-steps/paths/contained-path.mts';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';
import { runRecipes } from '../../../../../core/fix/engine/run-recipes.mts';
import { scriptRecipes } from '../python-recipes.mts';
import { localRunScript } from '../script-edits.mts';
import { directWriter } from '../../../../../core/fix/engine/writer.mts';

const { createGitRepository } = useGitFixtures();

const SCRIPT_RECIPES = scriptRecipes({ runScript: localRunScript, optionsFor: () => ({}) });

type RecipeOptions = {
  selectedRules?: readonly string[];
  recipes?: readonly unknown[];
  inputs?: Readonly<Record<string, unknown>> | undefined;
};

type Outcome = ReturnType<typeof runRecipes>;

type AppliedRecipes = {
  outcome: Outcome;
  exists: (name: string) => boolean;
  read: (name: string) => string;
};

export function applyRecipes(
  files: Readonly<Record<string, string>>,
  options: RecipeOptions = {},
): AppliedRecipes {
  const { selectedRules = [], recipes = SCRIPT_RECIPES, inputs } = options;
  const { root: projectRoot } = createGitRepository(files, { prefix: 'nitpicker-python-recipes-' });
  const outcome = runRecipes({
    projectRoot,
    files: Object.keys(files).map((name) => ({ path: name })),
    writer: directWriter(projectRoot),
    recipes,
    preset: 'python',
    selectedRules,
    accepts: (name: string) => name.endsWith('.py'),
    inputs,
  });
  return {
    outcome,
    exists: (name: string) => existsSync(containedPath(projectRoot, name)),
    read: (name: string) => readFileSync(containedPath(projectRoot, name), 'utf8'),
  };
}
