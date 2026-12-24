import { counterpartsOf } from '../../../shared/reference/counterparts.mts';
import { ruleEntry } from '../../../shared/reference/entry.mts';
import { RUST_ANALYZER_NAME, RUST_RULES_TOOL } from '../catalog/rust-config.mts';
import { CODE_RULES } from './rules/code-rules.mts';
import { LIBRARY_RULES } from './rules/library-rules.mts';
import type { RuleEntry } from '../../../shared/reference/typed/entry-types.mts';

const RULES = [...CODE_RULES, ...LIBRARY_RULES];

export const RUST_PRESET_RULE_IDS: readonly string[] = RULES.filter(
  ({ heldBack }) => heldBack === undefined,
).map(({ rule }) => rule);

/** The rules whose findings are listed and never fail the run. */
export const RUST_REPORT_ONLY_RULE_IDS: readonly string[] = RULES.filter(
  ({ reportOnly }) => reportOnly === true,
).map(({ rule }) => rule);

/** The rules that judge test code, which every other rule leaves out. */
export const RUST_TEST_RULE_IDS: readonly string[] = [
  'no-moving-image-in-tests',
  'no-shared-temp-path-in-tests',
  'no-test-without-assertion',
  'no-sleep-before-assertion-in-tests',
  'no-inherited-git-environment-in-tests',
];

export function rustRuleEntries(): RuleEntry[] {
  return RULES.map(({ rule, summary, why, allowed, heldBack, reportOnly }) => {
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
