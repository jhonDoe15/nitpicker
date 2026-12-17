import type { SpawnSyncOptionsWithStringEncoding, SpawnSyncReturns } from 'node:child_process';
import type { TrackedFinding } from '../../../../core/diff/comparison/model/finding-types.mts';
import { fieldsOf, optionalText } from '../../../../shared/values/readers.mts';

type JavaLocation = {
  readonly line?: number;
  readonly column?: number;
  readonly endLine?: number;
  readonly endColumn?: number;
};

export type JavaFinding = {
  readonly tool: string;
  readonly rule: string;
  readonly path: string;
  readonly identity?: string;
  readonly message?: string | undefined;
  readonly classification?: string;
  readonly location?: JavaLocation;
  readonly [field: string]: unknown;
};

export type JavaPolicy = {
  readonly snapshot?: string | undefined;
  readonly preset?: string | undefined;
  readonly baselineRoot?: string | undefined;
  readonly policyRoot?: string | undefined;
  readonly logRoot?: string | undefined;
  readonly logLabel?: string | undefined;
  readonly conventions?: unknown;
  readonly history?: unknown;
  readonly kotlinFormatter?: unknown;
  readonly duplicateSkippedFolders?: unknown;
  readonly layout?: unknown;
  readonly crapLimit?: unknown;
  readonly quick?: unknown;
  readonly fileLimits?: unknown;
  readonly exclude?: unknown;
  readonly exceptions?: unknown;
  readonly testSeconds?: unknown;
  readonly testConsoleAllow?: unknown;
  readonly javaStyle?: unknown;
  readonly javaStyleVoted?: unknown;
  readonly baselineMovesFile?: unknown;
  readonly analyzeGeneratedSources?: unknown;
  readonly [field: string]: unknown;
};

export type SourceReader = (file: string) => string | undefined;

export type JavaSpawn = (
  command: string,
  args: readonly string[],
  options: SpawnSyncOptionsWithStringEncoding,
) => SpawnSyncReturns<string>;

export type JavaEnvironment = Readonly<Record<string, string | undefined>>;

export function callUntyped(untyped: unknown, ...args: readonly unknown[]): unknown {
  if (typeof untyped !== 'function') {
    throw new TypeError('callUntyped needs a function');
  }
  return Reflect.apply(untyped, undefined, args);
}

function isJavaFinding(value: unknown): value is JavaFinding {
  return (
    typeof value === 'object' &&
    value !== null &&
    'tool' in value &&
    typeof value.tool === 'string' &&
    'rule' in value &&
    typeof value.rule === 'string' &&
    'path' in value &&
    typeof value.path === 'string'
  );
}

export function findingsOf(value: unknown): JavaFinding[] {
  return Array.isArray(value) ? value.filter(isJavaFinding) : [];
}

function isTrackedFinding(value: unknown): value is TrackedFinding {
  return (
    isJavaFinding(value) &&
    typeof value['identity'] === 'string' &&
    typeof value['message'] === 'string' &&
    typeof value['classification'] === 'string'
  );
}

export function trackedFindingsOf(value: unknown): TrackedFinding[] {
  return Array.isArray(value) ? value.filter(isTrackedFinding) : [];
}

export function javaPolicyOf(value: unknown): JavaPolicy {
  const fields = fieldsOf(value);
  return {
    ...fields,
    snapshot: optionalText(fields['snapshot']),
    preset: optionalText(fields['preset']),
    baselineRoot: optionalText(fields['baselineRoot']),
    policyRoot: optionalText(fields['policyRoot']),
    logRoot: optionalText(fields['logRoot']),
    logLabel: optionalText(fields['logLabel']),
  };
}

export function listedNames(names: readonly string[], limit: number): string {
  const shown = names.slice(0, limit);
  const rest = names.length - shown.length;
  return rest > 0 ? `${shown.join(', ')} and ${String(rest)} more` : shown.join(', ');
}
