import { counterpartsOf } from '../../../shared/reference/counterparts.mts';
import { ruleEntry } from '../../../shared/reference/entry.mts';
import { RUST_ANALYZER_NAME, RUST_RULES_TOOL } from '../catalog/rust-config.mts';
import { RUST_RULES } from '../catalog/rules/rule-ids.mts';
import type { RuleEntry } from '../../../shared/reference/typed/entry-types.mts';

export function rustRuleEntries(): RuleEntry[] {
  return RUST_RULES.map(({ rule, summary, why, allowed, heldBack, reportOnly }) => {
    const run = heldBack === undefined;
    const listed = reportOnly === true ? `Report-only. ${summary}` : summary;
    return ruleEntry({
      tool: RUST_RULES_TOOL,
      rule,
      page: 'rust-nitpicker',
      analyzers: { rust: [RUST_ANALYZER_NAME] },
      summary: run ? listed : `Not run by the preset yet. ${summary}`,
      why: heldBack ?? why,
      allowed,
      exception: run
        ? { key: 'exceptions', rule: `${RUST_RULES_TOOL}/${rule}` }
        : { note: 'The preset does not run this rule, so there is nothing to except.' },
      docs: [
        { label: 'Rust preset guide', path: 'docs/rust-preset.md', anchor: 'rules-of-its-own' },
        ...counterpartsOf(`${RUST_RULES_TOOL}/${rule}`),
      ],
    });
  });
}
