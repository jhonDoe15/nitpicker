import type { RuleEntry } from '../../../../../shared/reference/typed/entry-types.mts';
import { pmdGuideEntry } from '../../catalog-rules.mts';
import { VALUE_CHECKS } from '../../../adapters/review-rules/value-checks/value-check-texts.mts';
import { VALUE_CHECK_TEXTS } from './value-check-texts.mts';
import { required } from '../../../../../shared/logic/typed/term-parts.mts';

function entryOf({ rule, allowed }: { rule: string; allowed: string }): RuleEntry {
  const { summary, why, anchor } = required(
    VALUE_CHECK_TEXTS[rule],
    `reference text for the value check ${rule}`,
  );
  return pmdGuideEntry({ rule, summary, why, allowed, anchor });
}

export function valueCheckEntries(): RuleEntry[] {
  return VALUE_CHECKS.map(entryOf);
}
