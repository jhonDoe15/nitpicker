import type TypeScript from 'typescript';
import type { Finding } from '../static-checks/shared.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';
import { exceptionRoute } from '../../../../shared/exceptions/rule-names.mts';
import { appendSentence } from '../../../../shared/messages/exception-sentence.mts';
import { restrictedMatchers as untypedRestrictedMatchers } from '../../preset/eslint-config/test-honesty/restricted-matchers.mts';

export type HintInput = {
  readonly ruleId: string;
  readonly text: string;
  readonly relativePath: string;
  readonly node: TypeScript.Node | undefined;
  readonly sourceFile: TypeScript.SourceFile;
};

export type HintedFields = { readonly message: string; readonly allowedForm?: string };

export type Rewriter = (input: Omit<HintInput, 'ruleId'>) => string | HintedFields;

export type RouteSubject = { readonly rule: string; readonly path: string };

export function restrictedMatcherText(matcher: string): string | undefined {
  const text = fieldOf(untypedRestrictedMatchers, matcher);
  return typeof text === 'string' ? text : undefined;
}

const NO_ROUTE_RULES = new Set([
  'eslint/unused-disable-directive',
  'eslint/unused-enable-directive',
  'eslint/inline-config-disabled',
  'eslint/unattributed-message',
]);

export function eslintRoute({ rule, path: relativePath }: RouteSubject): string | undefined {
  return NO_ROUTE_RULES.has(rule)
    ? undefined
    : exceptionRoute({
        rule,
        path: relativePath,
        function: undefined,
        name: undefined,
        key: undefined,
      });
}

export function withEslintRoute(text: string, finding: RouteSubject): string {
  return appendSentence(text, eslintRoute(finding));
}

const METRIC_GROWTH_ADVICE = 'Put new code in a new function.';

export function metricGrowth(
  finding: Pick<Finding, 'rule' | 'path' | 'symbol'>,
  plan: { readonly label: string; readonly value: number },
): { readonly worseMessage: string; readonly worseAllowedForm: string } {
  return {
    worseMessage: withEslintRoute(
      `${finding.symbol ?? 'This function'} ${plan.label} grew from {base} to ${String(plan.value)}. ${METRIC_GROWTH_ADVICE}`,
      finding,
    ),
    worseAllowedForm: METRIC_GROWTH_ADVICE,
  };
}
