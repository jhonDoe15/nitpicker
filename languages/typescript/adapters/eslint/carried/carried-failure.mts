import { withInternalFrames } from '../../../../../shared/messages/crashes/internal-error.mts';
import { withTypeScriptHint } from '../../hints/tool-failure-hint.mts';
import type { EslintFinding } from '../typed/engine.mts';

/** What a run reports for a check that the lint carries when only that check failed. */
export function failedCheck(
  { tool, rule, name }: { readonly tool: string; readonly rule: string; readonly name: string },
  failure: unknown,
): EslintFinding {
  const error = withTypeScriptHint(failure);
  return {
    tool,
    rule,
    path: '.',
    identity: rule,
    message: `The ${name} that eslint-lint runs failed: ${withInternalFrames(error.message, failure)}`,
    classification: 'tool-error',
  };
}
