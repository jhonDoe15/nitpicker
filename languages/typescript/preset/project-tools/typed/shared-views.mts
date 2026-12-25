import { readRealInside as readRealInsideRaw } from '../../../../../shared/conventions/read-inside.mts';
import { textOf } from '../../../../../shared/values/readers.mts';
import { parsedJsonc as parsedJsoncRaw } from '../../../../../shared/jsonc/jsonc.mts';
import { readHeadPolicyFile as untypedReadHeadPolicyFile } from '../../../../../shared/head-policy.mts';
import type { JsoncResult, ToolSettings } from './tool-types.mts';

export function parsedJsonc(text: string): JsoncResult {
  const parsed = parsedJsoncRaw(text);
  return parsed.kind === 'json'
    ? { kind: 'json', value: parsed.value }
    : { kind: 'malformed', reason: textOf(parsed.reason) };
}

export function readRealInside(root: string, relative: string): string | undefined {
  return readRealInsideRaw(root, relative, 'utf8')?.toString();
}

export const readHeadPolicyFile: (environment: Readonly<Record<string, string | undefined>>) => {
  readonly tools?: Readonly<Record<string, ToolSettings | undefined>>;
} = untypedReadHeadPolicyFile;
