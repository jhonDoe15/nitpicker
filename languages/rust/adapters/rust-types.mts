import type { SpawnSyncReturns } from 'node:child_process';
import type { acquireFileLock } from '../../../core/tooling/file-lock.mts';
import type { Environment } from '../../../shared/processes/environment.mts';
import type { applyFindingExceptions } from '../../../shared/exceptions/finding-exceptions.mts';

type ExceptionEntries = Parameters<typeof applyFindingExceptions>[1];

export type ProcessResult = Pick<SpawnSyncReturns<string>, 'status' | 'stdout' | 'stderr'> & {
  readonly error?: { readonly code?: string; readonly message?: string } | undefined;
};

type SpawnOptions = {
  readonly cwd?: string;
  readonly env?: Readonly<Record<string, string | undefined>>;
  readonly encoding: 'utf8';
  readonly maxBuffer?: number;
  readonly timeout?: number;
  readonly input?: string;
};

export type Spawn = (
  program: string,
  args: readonly string[],
  options: SpawnOptions,
) => ProcessResult;

export type FindingRow = {
  readonly tool: string;
  readonly rule: string;
  readonly path: string;
  readonly identity: string;
  readonly message: string;
  readonly classification: string;
  readonly location?: { readonly line: number; readonly column?: number } | undefined;
  readonly [field: string]: unknown;
};

export type ToolFailure = Pick<FindingRow, 'rule' | 'message'>;

export type RustPolicy = {
  readonly snapshot?: string | undefined;
  readonly exclude?: readonly string[] | undefined;
  readonly exceptions?: ExceptionEntries | undefined;
  readonly fileLimits?: unknown;
  readonly baselineMovesFile?: string | undefined;
  readonly policyRoot?: string | undefined;
  readonly liveRoot?: string | undefined;
  readonly nestedProjects?: readonly string[] | undefined;
  readonly [field: string]: unknown;
};

export type CargoTarget = {
  readonly kinds: readonly string[];
  readonly srcPath: string;
};

export type CargoPackage = {
  readonly dependencyFree?: true;
  readonly featureInputs?: {
    readonly dependencies: readonly unknown[];
    readonly features: Readonly<Record<string, unknown>>;
  };
  readonly name: string;
  readonly manifestPath: string;
  readonly edition: string;
  readonly targets: readonly CargoTarget[];
};

export type CargoWorkspace = {
  readonly workspaceRoot: string;
  readonly packages: readonly CargoPackage[];
};

export type RustContext = {
  readonly projectRoot: string;
  readonly environment: Environment;
  readonly spawn?: Spawn | undefined;
  readonly acquireLock?: typeof acquireFileLock | undefined;
  readonly timeoutMs: number;
  readonly targetDirectory: string;
  readonly liveRoot: string;
  readonly nestedProjects?: readonly string[] | undefined;
  readonly snapshot: string;
  readonly baselineRoot?: string | undefined;
};

export type LintLevelSource = 'lint' | 'warnings';

export type Diagnostic = {
  readonly tool: string;
  readonly rule: string;
  readonly file: string;
  readonly line: number;
  readonly column?: number | undefined;
  readonly message: string;
  readonly error: boolean;
  readonly level?: LintLevelSource | undefined;
  readonly target?: CargoTarget | undefined;
};

export type RustSource = {
  readonly path: string;
  readonly text: string;
  readonly test: boolean;
  readonly testLines: readonly (readonly [number, number])[];
};
