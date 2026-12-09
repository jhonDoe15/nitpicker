import { KOTLIN_LISTED_RULES } from '../../../catalog/kotlin/rules/kotlin-rule-list.mts';
import { DETEKT_RULE } from '../../../catalog/kotlin/kotlin-exceptions.mts';
import { exceptionHint as untypedExceptionHint } from '../../../../../shared/rules/exceptions.mts';
import {
  appendSentence as untypedAppendSentence,
  hasExceptionRoute as untypedHasExceptionRoute,
} from '../../../../../shared/messages/exception-sentence.mts';
import { type RuleFinding, withAllowedForm } from './kotlin-rules.mts';

const exceptionHint: (rule: string, path: string) => string = untypedExceptionHint;
const appendSentence: (message: string, sentence: string) => string = untypedAppendSentence;
const hasExceptionRoute: (message: string) => boolean = untypedHasExceptionRoute;

const LISTED_RULES = new Set(KOTLIN_LISTED_RULES);

function isKotlinFindingRule(rule: string): boolean {
  return DETEKT_RULE.test(rule) || LISTED_RULES.has(rule);
}

function exceptionRuleOf(finding: RuleFinding): string {
  const printed = `${finding.tool}/${finding.rule}`;
  return LISTED_RULES.has(printed) ? printed : finding.rule;
}

function liftable(finding: RuleFinding): finding is RuleFinding & { readonly path: string } {
  return (
    finding.classification === 'enforceable' &&
    typeof finding.path === 'string' &&
    isKotlinFindingRule(exceptionRuleOf(finding)) &&
    !hasExceptionRoute(finding.message)
  );
}

export function withKotlinRuleMessage(finding: RuleFinding): RuleFinding {
  const shaped = withAllowedForm(finding);
  if (!liftable(shaped)) {
    return shaped;
  }
  return {
    ...shaped,
    message: appendSentence(shaped.message, exceptionHint(exceptionRuleOf(shaped), shaped.path)),
  };
}

export function applyKotlinRuleMessages(findings: readonly RuleFinding[]): RuleFinding[] {
  return findings.map(withKotlinRuleMessage);
}
