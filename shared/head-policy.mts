import { mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { readOnce } from './values/caching/frozen-reads.mts';
import { latestOnly } from './values/caching/latest-only.mts';
import { memoized } from './values/caching/memoized.mts';
import type { NitpickerConfig } from './values/config-types.mts';
import { fieldOf } from './values/readers.mts';
import { engineEnvironment } from './engine/engine-environment.config.mts';

export const HEAD_POLICY_ENV = 'NITPICKER_POLICY';

const POLICY_PRESETS: readonly string[] = ['javascript'];

type KeptKey =
  | 'react'
  | 'i18n'
  | 'preset'
  | 'tools'
  | 'duplicates'
  | 'testConsole'
  | 'protocols'
  | 'history'
  | 'rules';

export type HeadPolicy = Required<
  Pick<NitpickerConfig, 'exclude' | 'layout' | 'exceptions' | 'thresholds'>
> &
  Pick<NitpickerConfig, KeptKey>;

type Environment = Readonly<Record<string, string | undefined>>;
type WrittenPolicy = { readonly policyFile: string; readonly text: string };
type PolicySource = WrittenPolicy | { readonly policyFile: undefined; readonly text: undefined };

const KEPT_SETTINGS = [
  'react',
  'i18n',
  'tools',
  'duplicates',
  'testConsole',
  'protocols',
  'history',
  'rules',
] as const;

function keptSettings(config: NitpickerConfig): Readonly<Record<string, unknown>> {
  return Object.fromEntries(
    Object.entries(config).filter(
      ([key, value]) => KEPT_SETTINGS.some((kept) => kept === key) && value !== undefined,
    ),
  );
}

export function resolveHeadPolicy(config: NitpickerConfig = {}): HeadPolicy {
  return {
    exclude: config.exclude ?? [],
    layout: config.layout ?? {},
    exceptions: config.exceptions ?? [],
    thresholds: config.thresholds ?? {},
    ...(POLICY_PRESETS.includes(String(config.preset)) ? { preset: config.preset } : {}),
    ...keptSettings(config),
  };
}

function writtenPolicyFile(policy: unknown): {
  readonly policyFile: string;
  readonly remove: () => void;
} {
  const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-policy-'));
  const policyFile = path.join(directory, 'policy.json');
  function discard(): void {
    rmSync(directory, { recursive: true, force: true });
  }
  function remove(): void {
    process.off('exit', discard);
    discard();
  }
  process.once('exit', discard);
  try {
    writeFileSync(policyFile, `${JSON.stringify(policy)}\n`);
  } catch (error) {
    remove();
    throw error;
  }
  return { policyFile, remove };
}

export function withHeadPolicyFile<Result>(
  policy: unknown,
  operation: (policyFile: string) => Result,
): Result {
  const { policyFile, remove } = writtenPolicyFile(policy);
  try {
    return operation(policyFile);
  } finally {
    remove();
  }
}

export async function withHeadPolicyFileAsync<Result>(
  policy: unknown,
  operation: (policyFile: string) => Promise<Result>,
): Promise<Result> {
  const { policyFile, remove } = writtenPolicyFile(policy);
  try {
    return await operation(policyFile);
  } finally {
    remove();
  }
}

export function headPolicyEnvironment(policyFile: string): Record<string, string> {
  return { [HEAD_POLICY_ENV]: policyFile };
}

type StampedFile = { readonly policyFile: string; readonly stamp: string };

const stamped = readOnce((policyFile: string): StampedFile => {
  const { ino, size, mtimeNs, ctimeNs } = statSync(policyFile, { bigint: true });
  return { policyFile, stamp: [ino, size, mtimeNs, ctimeNs].join(':') };
});

const latestSource = latestOnly(
  ({ policyFile }: StampedFile): WrittenPolicy => ({
    policyFile,
    text: readFileSync(policyFile, 'utf8'),
  }),
  (left, right) => left.policyFile === right.policyFile && left.stamp === right.stamp,
);

const parsedPolicy = latestOnly(
  ({ policyFile, text }: WrittenPolicy) => parsePolicy(policyFile, text),
  (left, right) => left === right,
);

export function readHeadPolicyFile(environment: Environment): Readonly<Record<string, unknown>> {
  const source = readHeadPolicySource(environment);
  return source.policyFile === undefined ? {} : parsedPolicy(source);
}

const keepsMetricRecords = memoized(
  (policyFile: string) =>
    fieldOf(readHeadPolicyFile({ [HEAD_POLICY_ENV]: policyFile }), 'metrics') !== false,
);

export function recordsMetrics(environment: Environment = engineEnvironment()): boolean {
  const policyFile = environment[HEAD_POLICY_ENV] ?? '';
  return policyFile === '' || keepsMetricRecords(policyFile);
}

export function readHeadPolicySource(environment: Environment): PolicySource {
  const policyFile = environment[HEAD_POLICY_ENV];
  return policyFile === undefined || policyFile === ''
    ? { policyFile: undefined, text: undefined }
    : latestSource(stamped(policyFile));
}

function parsePolicy(policyFile: string, text: string): Readonly<Record<string, unknown>> {
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch (error) {
    throw new Error(
      `${HEAD_POLICY_ENV} file ${policyFile} is not valid JSON: ${error instanceof Error ? error.message : String(error)}`,
      { cause: error },
    );
  }
  if (!isPolicyObject(parsed)) {
    throw new TypeError(`${HEAD_POLICY_ENV} file ${policyFile} must contain a JSON object`);
  }
  return parsed;
}

function isPolicyObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}
