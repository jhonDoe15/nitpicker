import type { TSESLint } from '@typescript-eslint/utils';
import { resolveTestTimeouts } from '../../../../../../../../shared/test-timeouts/resolve.mts';
import { fieldsOf } from '../../../../../../../../shared/values/readers.mts';

export type TimeoutLimits = {
  readonly hookDeclarationCeilingMs: number;
  readonly testDeclarationCeilingMs: number;
};

type Policy = Readonly<Record<string, unknown>>;

export function timeoutPolicy(settings: TSESLint.SharedConfigurationSettings): Policy {
  const configured = settings['nitpickerTestTimeoutPolicy'];
  return fieldsOf(configured);
}

export function timeoutLimits(policy: Policy, file: string, integration: boolean): TimeoutLimits {
  return resolveTestTimeouts(policy, {
    file,
    language: policy['preset'] === 'javascript' ? 'javascript' : 'typescript',
    integration,
  });
}
