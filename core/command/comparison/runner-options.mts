import { allRecipes } from '../../fix/recipes/all-recipes.mts';
import type { ComparisonCli } from './run-context.mts';

export function runnerOptions(cli: ComparisonCli): Record<string, unknown> {
  return {
    scope: cli.scope,
    labels: cli.labels,
    progress: cli.progress,
    runTasks: cli.runTasks,
    sharedBaseWorktree: cli.sharedBaseWorktree,
    environment: cli.options.cache
      ? cli.environment
      : { ...cli.environment, NITPICKER_JAVA_RESULT_STORE: 'off' },
    fixRecipes: allRecipes(),
    warn: (message: string) => cli.stderr.write(`nitpicker: ${message}\n`),
  };
}
