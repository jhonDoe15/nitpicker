import { fieldOf } from '../../../../../../shared/values/readers.mts';

export type TypedLinter = 'tsgolint' | 'tsrs';

export function typedLinterOf(policy: unknown): TypedLinter {
  const named = fieldOf(fieldOf(fieldOf(policy, 'tools'), 'eslint'), 'typedLinter');
  return named === 'tsrs' ? 'tsrs' : 'tsgolint';
}
