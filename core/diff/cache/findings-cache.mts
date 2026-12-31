import { createHash } from 'node:crypto';
import path from 'node:path';
import { type CacheStore, createDirectoryStore, resolveCacheDirectory } from './cache-stores.mts';
import { cacheEntryText } from './entries/cache-entry.mts';
import { parseAnalyzerReport } from '../comparison/finding-schema.mts';
import { type AnalyzerMetadata, metadataValue } from '../execution/report/analyzer-metadata.mts';
import type { TaskCheckpoint } from '../execution/tasks.mts';
import { nitpickerCodeFingerprint } from './code-fingerprint.mts';
import type { AnalyzerReport } from '../../../shared/values/findings.mts';
import { fieldOf } from '../../../shared/values/readers.mts';
import { engineFile, engineIdentity } from './keys/engine-identity.mts';
import type { Environment } from '../../../shared/processes/environment.mts';
import { runSelection } from '../../../shared/processes/run-projects/run-projects.mts';

export type FindingsCache = {
  readonly read: (analyzer: unknown, resolved?: AnalyzerMetadata) => AnalyzerReport | undefined;
  readonly write: (
    analyzer: unknown,
    report: AnalyzerReport,
    resolved?: AnalyzerMetadata,
  ) => boolean;
  readonly checkpointOf?: (
    analyzer: unknown,
    resolved?: AnalyzerMetadata,
  ) => TaskCheckpoint | undefined;
  readonly recover?: (analyzer: unknown, resolved?: AnalyzerMetadata) => AnalyzerReport | undefined;
};

type CacheKeyRequest = {
  readonly mergeBaseSha: string;
  readonly projectRelativePath: string;
  readonly analyzer: unknown;
  readonly resolved?: AnalyzerMetadata | undefined;
  readonly configOverrides?: unknown;
  readonly headPolicy?: unknown;
  readonly codeFingerprint?: string;
  readonly engine?: string;
  readonly environment?: Environment;
};

type CacheRequest = Omit<CacheKeyRequest, 'analyzer' | 'resolved'> & {
  readonly store: CacheStore | undefined;
  readonly directory: string | undefined;
};

type Attempt<T> =
  | { readonly kind: 'done'; readonly value: T }
  | { readonly kind: 'failed'; readonly error: unknown };

const parseJson: (text: string) => unknown = JSON.parse;

const CACHE_SCHEMA = 1;

const UNAVAILABLE_STORE: CacheStore = { get: () => undefined, put: () => false };

const STEP_SWITCHES = [
  'NITPICKER_TYPED_ENGINE',
  'NITPICKER_STRUCTURE_ENGINE',
  'NITPICKER_NEAR_DUPLICATE_ENGINE',
  'NITPICKER_DEAD_CODE_ENGINE',
];

export function cacheKey({
  mergeBaseSha,
  projectRelativePath,
  analyzer,
  resolved,
  configOverrides = [],
  headPolicy = {},
  codeFingerprint = nitpickerCodeFingerprint(),
  environment = process.env,
  engine = engineIdentity(environment),
}: CacheKeyRequest): string {
  return createHash('sha256')
    .update(
      JSON.stringify([
        CACHE_SCHEMA,
        codeFingerprint,
        mergeBaseSha,
        projectRelativePath,
        fieldOf(analyzer, 'name'),
        metadataValue(analyzer, 'version', resolved),
        metadataValue(analyzer, 'configurationHash', resolved),
        configOverrides,
        headPolicy,
        fieldOf(analyzer, 'legacyInventory'),
        ...(fieldOf(analyzer, 'quick') === true ? ['quick'] : []),
        engine,
        ...(environment['NITPICKER_JAVA_RUNNER'] === 'own' ? ['own-java-runner'] : []),
        ...STEP_SWITCHES.filter((name) => environment[name] === 'off'),
        ...(fieldOf(analyzer, 'sharesRunBuilds') === true ? runSelection(environment) : []),
      ]),
    )
    .digest('hex');
}

export { resolveCacheDirectory };

function readReport(store: CacheStore, key: string, analyzer: unknown): AnalyzerReport | undefined {
  const text = store.get(key);
  const entry = text === undefined ? undefined : parseJson(text);
  if (text === undefined || fieldOf(entry, 'key') !== key) {
    return undefined;
  }
  const report = parseAnalyzerReport(entry, String(fieldOf(analyzer, 'name')));
  store.keep?.(key, text);
  return report;
}

export function createFindingsCache({
  store,
  directory,
  codeFingerprint = nitpickerCodeFingerprint(),
  ...keyed
}: CacheRequest): FindingsCache {
  const environment = keyed.environment ?? process.env;
  const started = engineFile(environment);
  const engine = engineIdentity(environment);
  const backend =
    store ?? (directory === undefined ? UNAVAILABLE_STORE : createDirectoryStore(directory));
  function keyFor(analyzer: unknown, resolved: AnalyzerMetadata | undefined): string {
    return cacheKey({
      ...keyed,
      analyzer,
      resolved,
      configOverrides: keyed.configOverrides ?? [],
      headPolicy: keyed.headPolicy ?? {},
      codeFingerprint,
      engine,
    });
  }
  return {
    read(analyzer: unknown, resolved?: AnalyzerMetadata): AnalyzerReport | undefined {
      const outcome = attempt(() => readReport(backend, keyFor(analyzer, resolved), analyzer));
      return outcome.kind === 'done' ? outcome.value : undefined;
    },
    write(analyzer: unknown, report: AnalyzerReport, resolved?: AnalyzerMetadata): boolean {
      const outcome = attempt(() => {
        if (engineFile(environment) !== started) {
          return false;
        }
        const key = keyFor(analyzer, resolved);
        return backend.put(key, cacheEntryText(key, report));
      });
      return outcome.kind === 'done' && outcome.value;
    },
    ...checkpointsIn(store?.directory ?? directory, keyFor),
  };
}

function checkpointsIn(
  directory: string | undefined,
  keyFor: (analyzer: unknown, resolved: AnalyzerMetadata | undefined) => string,
): Pick<FindingsCache, 'checkpointOf' | 'recover'> {
  if (directory === undefined) {
    return {};
  }
  const local = createDirectoryStore(directory);
  return {
    checkpointOf(analyzer: unknown, resolved?: AnalyzerMetadata): TaskCheckpoint {
      const key = keyFor(analyzer, resolved);
      return { key, file: path.join(directory, `${key}.json`) };
    },
    recover(analyzer: unknown, resolved?: AnalyzerMetadata): AnalyzerReport | undefined {
      const outcome = attempt(() => readReport(local, keyFor(analyzer, resolved), analyzer));
      return outcome.kind === 'done' ? outcome.value : undefined;
    },
  };
}

function attempt<T>(action: () => T): Attempt<T> {
  try {
    return { kind: 'done', value: action() };
  } catch (error) {
    return { kind: 'failed', error };
  }
}
