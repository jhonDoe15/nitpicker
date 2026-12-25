import { textOf } from '../../../../../shared/values/readers.mts';
import { KOTLIN_LISTED_RULES } from '../../../catalog/kotlin/rules/kotlin-rule-list.mts';
import { DETEKT_RULE } from '../../../catalog/kotlin/kotlin-exceptions.mts';
import { exceptionHint } from '../../../../../shared/rules/exceptions.mts';
import {
  appendSentence,
  hasExceptionRoute,
} from '../../../../../shared/messages/exception-sentence.mts';
import { type RuleFinding, withAllowedForm } from './kotlin-rules.mts';

const LISTED_RULES = new Set(KOTLIN_LISTED_RULES);

function isKotlinFindingRule(rule: string): boolean {
  return DETEKT_RULE.test(rule) || LISTED_RULES.has(rule);
}

function exceptionRuleOf(finding: RuleFinding): string {
  const printed = `${finding.tool}/${finding.rule}`;
  return LISTED_RULES.has(printed) ? printed : finding.rule;
}

function liftable<Found extends RuleFinding>(
  finding: Found,
): finding is Found & { readonly path: string } {
  return (
    finding.classification === 'enforceable' &&
    typeof finding.path === 'string' &&
    isKotlinFindingRule(exceptionRuleOf(finding)) &&
    !hasExceptionRoute(textOf(finding.message))
  );
}

export function withKotlinRuleMessage<Found extends RuleFinding>(finding: Found): Found {
  const shaped = withAllowedForm(finding);
  if (!liftable(shaped)) {
    return shaped;
  }
  return {
    ...shaped,
    message: appendSentence(
      textOf(shaped.message),
      exceptionHint(exceptionRuleOf(shaped), shaped.path),
    ),
  };
}

export function applyKotlinRuleMessages<Found extends RuleFinding>(
  findings: readonly Found[],
): Found[] {
  return findings.map((finding) => withKotlinRuleMessage(finding));
}
