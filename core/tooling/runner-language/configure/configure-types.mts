import { withLegacyInventory } from '../../../../shared/inventory/legacy-inventory.mts';

export type ToolSettings = Readonly<
  Record<string, { readonly precedence: readonly string[] } | undefined>
>;

export type InvocationContext = {
  readonly projectRoot: string;
  readonly toolRoot: string;
  readonly mutationScope?: unknown;
  readonly snapshot?: string | undefined;
  readonly projectPolicyRoot?: string | undefined;
  readonly baselineRoot?: string | undefined;
  readonly logRoot?: string | undefined;
  readonly logLabel?: string | undefined;
  readonly baselineMovesFile?: string | undefined;
};

type Invocation = { readonly args: readonly string[]; readonly [field: string]: unknown };

export type RunnerAnalyzer = {
  readonly name: string;
  readonly configurationHash: string;
  readonly createInvocation: (context: InvocationContext) => Invocation;
  readonly resolveConfigurationHash?: (policyRoot: string) => string;
  readonly [field: string]: unknown;
};

export type ExceptionEntry = {
  readonly rule: unknown;
  readonly paths: unknown;
  readonly function?: unknown;
  readonly [field: string]: unknown;
};

export type RunnerConfig = {
  readonly thresholds?: Readonly<Record<string, unknown>> | undefined;
  readonly exclude?: readonly string[] | undefined;
  readonly exceptions?: readonly ExceptionEntry[] | undefined;
  readonly mutationOff?: true | false;
  readonly buildOff?: true | false;
  readonly duplicates?: { readonly skippedFolders?: unknown } | undefined;
  readonly tools?: ToolSettings | undefined;
  readonly testConsole?: { readonly allow?: unknown } | undefined;
};

export type ConfigureOptions = RunnerConfig & {
  readonly legacyInventory?: string | undefined;
  readonly styleFiles?: ((policyRoot: string) => string[]) | undefined;
};

export type LanguageConfiguration<Options extends ConfigureOptions> = {
  readonly formatterArguments?: (options: Options) => string[];
  readonly buildArguments?: (options: Options) => string[];
  readonly projectConfigDirectories?: (tools: ToolSettings) => string[];
  readonly declaredDigest?: (tools: ToolSettings) => ((policyRoot: string) => string) | undefined;
  readonly movesArguments?: (analyzer: RunnerAnalyzer, context: InvocationContext) => string[];
};

export const withInventory: (analyzer: RunnerAnalyzer, legacyInventory: string) => RunnerAnalyzer =
  withLegacyInventory;
