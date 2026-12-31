import type { ExceptionEntry } from '../../../../shared/exceptions/finding-exceptions.mts';
import type { ConsoleAllow } from '../test-times/console-findings.mts';
import type { SpawnSyncOptionsWithStringEncoding, SpawnSyncReturns } from 'node:child_process';
import type { TrackedFinding } from '../../../../core/diff/comparison/model/finding-types.mts';
import type { FeatureLayoutInput } from '../../../../shared/rules/features/typed/role-types.mts';
import { fieldsOf, type Fields } from '../../../../shared/values/readers.mts';
import type { ToolPrecedence } from '../kotlin/typed/kotlin-tool-types.mts';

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
  readonly liveRoot?: string | undefined;
  readonly policyRoot?: string | undefined;
  readonly logRoot?: string | undefined;
  readonly logLabel?: string | undefined;
  readonly conventions?: Fields | undefined;
  readonly history?: unknown;
  readonly kotlinFormatter?: string | undefined;
  readonly duplicateSkippedFolders?: readonly string[] | undefined;
  readonly layout?: FeatureLayoutInput | undefined;
  readonly crapLimit?: number | undefined;
  readonly quick?: true | undefined;
  readonly fileLimits?: Readonly<Record<string, number>> | undefined;
  readonly exclude?: readonly string[] | undefined;
  readonly exceptions?: readonly ExceptionEntry[] | undefined;
  readonly testSeconds?: unknown;
  readonly testConsoleAllow?: readonly ConsoleAllow[] | undefined;
  readonly javaStyle?: string | undefined;
  readonly javaStyleVoted?: true | undefined;
  readonly baselineMovesFile?: string | undefined;
  readonly analyzeGeneratedSources?: true | undefined;
  readonly engineSetting?: unknown;
  readonly toolPrecedence?: ToolPrecedence | undefined;
  readonly kotlinDetektConfig?: string | undefined;
  readonly neverReturns?: readonly string[] | undefined;
  readonly mutationOff?: true | undefined;
  readonly changedFiles?: readonly string[] | undefined;
  readonly [field: string]: unknown;
};

const POLICY_TEXTS = [
  'snapshot',
  'preset',
  'baselineRoot',
  'liveRoot',
  'policyRoot',
  'logRoot',
  'logLabel',
];

export type SourceReader = (file: string) => string | undefined;

export type SpawnResult = Pick<SpawnSyncReturns<string>, 'status' | 'stdout' | 'stderr'> &
  Partial<Pick<SpawnSyncReturns<string>, 'signal'>> & {
    readonly error?: (Error & { readonly code?: string }) | undefined;
  };
export type JavaSpawn = (
  command: string,
  args: readonly string[],
  options: Omit<SpawnSyncOptionsWithStringEncoding, 'cwd' | 'input'> & {
    readonly cwd?: string | undefined;
    readonly input?: string | undefined;
  },
) => SpawnResult;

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

function isJavaPolicy(value: Fields): value is JavaPolicy {
  return POLICY_TEXTS.every((name) => ['string', 'undefined'].includes(typeof value[name]));
}

export function javaPolicyOf(value: unknown): JavaPolicy {
  const fields = fieldsOf(value);
  if (!isJavaPolicy(fields)) {
    throw new TypeError(`The Java policy needs text in ${POLICY_TEXTS.join(', ')}`);
  }
  return fields;
}
