import type { Finding } from '../../static-checks/shared.mts';
import type { Ratchet } from '../../../../../core/diff/comparison/model/finding-types.mts';

export type EslintFinding = Finding & {
  allowedForm?: string;
  anchor?: { readonly key: string };
  ratchet?: Ratchet;
};

export type TestEnvironments = {
  readonly environment?: unknown;
  readonly scopes?: unknown;
  readonly aliases?: unknown;
  readonly setupFiles?: unknown;
  readonly globalDom?: unknown;
  readonly notice?: { readonly path: string; readonly message: string };
};

export type EslintMessage = {
  readonly ruleId?: unknown;
  readonly messageId?: unknown;
  readonly message?: unknown;
  readonly fatal?: unknown;
  readonly line?: unknown;
  readonly column?: unknown;
  readonly endLine?: unknown;
  readonly endColumn?: unknown;
  readonly chainUses?: number;
};

type EslintResult = { readonly filePath?: unknown; readonly messages?: unknown };

export function isFieldRecord(value: unknown): value is EslintMessage & EslintResult {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}
