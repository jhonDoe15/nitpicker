import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fieldOf, textOf } from './values/readers.mts';
import type { NitpickerConfig } from './values/config-types.mts';

export const HEAD_POLICY_ENV = 'NITPICKER_POLICY';

const POLICY_PRESETS: readonly string[] = ['javascript'];

type KeptKey =
  'react' | 'i18n' | 'preset' | 'tools' | 'duplicates' | 'testConsole' | 'protocols' | 'history';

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
] as const;

function keptSettings(config: NitpickerConfig): Partial<Pick<NitpickerConfig, KeptKey>> {
  return Object.fromEntries(
    KEPT_SETTINGS.filter((key) => config[key] !== undefined).map((key) => [key, config[key]]),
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

export function withHeadPolicyFile<Result>(
  policy: unknown,
  operation: (policyFile: string) => Result,
): Result {
  const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-policy-'));
  const policyFile = path.join(directory, 'policy.json');
  try {
    writeFileSync(policyFile, `${JSON.stringify(policy)}\n`);
    return operation(policyFile);
  } finally {
    rmSync(directory, { recursive: true, force: true });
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
      `${HEAD_POLICY_ENV} file ${policyFile} is not valid JSON: ${textOf(fieldOf(error, 'message'))}`,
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
