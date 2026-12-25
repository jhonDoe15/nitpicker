import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import type { NitpickerConfig } from './values/config-types.mts';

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
type PolicySource =
  | { readonly policyFile: string; readonly text: string }
  | { readonly policyFile: undefined; readonly text: undefined };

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

export function readHeadPolicyFile(environment: Environment): Readonly<Record<string, unknown>> {
  const source = readHeadPolicySource(environment);
  return source.policyFile === undefined ? {} : parsePolicy(source.policyFile, source.text);
}

export function readHeadPolicySource(environment: Environment): PolicySource {
  const policyFile = environment[HEAD_POLICY_ENV];
  return policyFile === undefined || policyFile === ''
    ? { policyFile: undefined, text: undefined }
    : { policyFile, text: readFileSync(policyFile, 'utf8') };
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
