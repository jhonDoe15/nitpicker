export const ANALYZER_TIMEOUT_MS = 30 * 60 * 1000;
const MUTATION_TIMEOUT_MS = 70 * 60 * 1000;
const MUTATION_SHARD_WEIGHT = 90;
export const UNRESOLVED_VERSION = 'unresolved';

export type RunnerInvocationContext = {
  readonly projectRoot: string;
  readonly toolRoot: string;
  readonly liveProjectRoot?: string;
  readonly baselineMovesFile?: string | undefined;
  readonly mutationScope?: unknown;
};

export type RunnerInvocation = { command: string; args: string[]; cwd: string };

export type RunnerLanguageAnalyzer<Context = RunnerInvocationContext> = {
  readonly name: string;
  readonly inputs: { readonly scope: string };
  readonly publishesModuleImports?: true;
  readonly version: string;
  readonly resolveVersion: (liveProjectRoot: string) => string;
  readonly configurationHash: string;
  readonly exclusions: string[];
  readonly reportedTools: readonly string[];
  readonly switchableParts?: readonly string[];
  readonly dependencies?: readonly string[];
  readonly toleratedDependencyErrors?: readonly string[];
  readonly shardWeight?: number;
  readonly timeoutMs: number;
  readonly createInvocation: (context: Context) => RunnerInvocation;
};

export function mutationRun(
  testsAnalyzer: string,
  toleratedDependencyErrors: readonly string[],
): {
  readonly dependencies: readonly string[];
  readonly toleratedDependencyErrors: readonly string[];
  readonly shardWeight: number;
  readonly timeoutMs: number;
} {
  return {
    dependencies: [testsAnalyzer],
    toleratedDependencyErrors,
    shardWeight: MUTATION_SHARD_WEIGHT,
    timeoutMs: MUTATION_TIMEOUT_MS,
  };
}
