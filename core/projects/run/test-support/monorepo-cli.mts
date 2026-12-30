import type { CliOptions, TextOutput } from '../../../cli-context.mts';
import type { MonorepoCli } from '../../project-types.mts';

export function monorepoCli(
  options: Partial<CliOptions> = {},
  stderr: TextOutput = { write: () => true },
): MonorepoCli {
  return {
    arguments_: [],
    environment: {},
    spawnEnvironment: {},
    interactive: false,
    options: {
      analyzerNames: [],
      ruleFilters: [],
      fix: false,
      dryRun: false,
      details: false,
      quick: false,
      deferExit: false,
      metrics: false,
      all: false,
      help: false,
      version: false,
      json: false,
      cache: false,
      staged: false,
      ...options,
    },
    stdout: { write: () => true },
    stderr,
    progress: stderr,
    runTasks: () => Promise.reject(new Error('not run')),
    analyzers: undefined,
    snapshotAnalyzers: undefined,
    currentProjectRoot: undefined,
    workingDirectory: undefined,
    indexFile: undefined,
    scope: undefined,
  };
}
