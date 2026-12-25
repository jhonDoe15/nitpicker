import type { SkippedPair } from '../../near-duplicates/engine.mts';
import { RULE_IDS } from '../../policy.mts';
import type { Finding } from '../../values/findings.mts';
import type { RuleContext } from '../facts/typed/fact-types.mts';
import { crashFindings, type RuleCrash } from './rule-crashes.mts';

function fileOfUnit(id: string): string {
  return id.slice(0, id.indexOf('#'));
}

function skippedCrash({ units, reason }: SkippedPair): RuleCrash {
  const [first = ''] = units;
  return {
    rule: RULE_IDS.nearDuplicate,
    file: fileOfUnit(first),
    subject: units.map((unit) => `\`${unit}\``).join(' with '),
    error: reason,
  };
}

export function skippedPairFindings(
  skipped: readonly SkippedPair[],
  { analyzerName, isExcepted }: RuleContext,
): Finding[] {
  const reported = skipped.filter(
    ({ units }) => !units.some((id) => isExcepted(RULE_IDS.nearDuplicate, fileOfUnit(id))),
  );
  return crashFindings(reported.map(skippedCrash), analyzerName);
}
