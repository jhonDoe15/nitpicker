import { fieldOf } from '../../../../../shared/values/readers.mts';
import { ERROR_TYPED_TEXT } from '../../eslint-error-text/error-typed-text.mts';

const UNSAFE_RULES = new Set([
  '@typescript-eslint/no-unsafe-member-access',
  '@typescript-eslint/no-unsafe-call',
  '@typescript-eslint/no-unsafe-assignment',
  '@typescript-eslint/no-unsafe-argument',
  '@typescript-eslint/no-unsafe-return',
]);

const REDUNDANT_CONSTITUENTS = '@typescript-eslint/no-redundant-type-constituents';

const ERROR_CONSTITUENT_TEXT = /is an 'error' type that acts as 'any'/u;

function isErrorTypedReport(message: unknown): boolean {
  const ruleId = fieldOf(message, 'ruleId');
  const text = fieldOf(message, 'message');
  if (typeof ruleId !== 'string' || typeof text !== 'string') {
    return false;
  }
  return (
    (UNSAFE_RULES.has(ruleId) && ERROR_TYPED_TEXT.test(text)) ||
    (ruleId === REDUNDANT_CONSTITUENTS && ERROR_CONSTITUENT_TEXT.test(text))
  );
}

export function withoutErrorTypedReports(messages: readonly unknown[]): unknown[] {
  return messages.filter((message) => !isErrorTypedReport(message));
}
