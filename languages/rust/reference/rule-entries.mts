import { counterpartsOf } from '../../../shared/reference/counterparts.mts';
import { ruleEntry } from '../../../shared/reference/entry.mts';
import { RUST_ANALYZER_NAME, RUST_RULES_TOOL } from '../catalog/rust-config.mts';
import type { RuleEntry } from '../../../shared/reference/typed/entry-types.mts';

type RuleText = {
  readonly rule: string;
  readonly summary: string;
  readonly why: string;
  readonly allowed: string;
};

const RULES: readonly RuleText[] = [
  {
    rule: 'no-unchecked-byte-slice',
    summary:
      'A string sliced at a byte offset that is not known to be a char boundary: an offset passed in, stored in a field, taken from a different string, or moved by arithmetic.',
    why: 'Slicing a `str` panics when an end falls inside a multi-byte character. Offsets found in the same string (`find`, `char_indices`, `len`) are boundaries; offsets from elsewhere work on ASCII and panic on the first multi-byte text.',
    allowed: '`text.get(a..b)`, `char_indices`, or `floor_char_boundary`.',
  },
  {
    rule: 'no-skipped-pool-settings',
    summary:
      'Parallel work (`par_iter`, `rayon::join`) that runs outside the worker pool configured with `stack_size` or `num_threads`, or before `build_global()` sets up the global pool.',
    why: 'Work outside `pool.install(..)` runs on the global pool, and work before `build_global()` starts the global pool with default settings, so the larger stack or the thread count silently does not apply.',
    allowed:
      'Run the work inside `pool.install(..)`, and build the global pool before any parallel work.',
  },
  {
    rule: 'no-ignored-global-init',
    summary:
      'The result of a one-shot process-wide initialiser (`build_global`, `set_logger`, `set_global_default`, `try_init`) thrown away by `let _ =`, `.ok()`, a default or `drop`.',
    why: 'These calls fail when the process-wide instance was already set, and then the settings they carry never apply. Dropping the error hides that.',
    allowed: 'Handle or report the error.',
  },
];

export const RUST_RULE_IDS: readonly string[] = RULES.map(({ rule }) => rule);

export function rustRuleEntries(): RuleEntry[] {
  return RULES.map(({ rule, summary, why, allowed }) =>
    ruleEntry({
      tool: RUST_RULES_TOOL,
      rule,
      page: 'rust-nitpicker',
      analyzers: { rust: [RUST_ANALYZER_NAME] },
      summary,
      why,
      allowed,
      exception: { key: 'exceptions', rule: `${RUST_RULES_TOOL}/${rule}` },
      docs: [
        { label: 'Rust preset guide', path: 'docs/rust-preset.md', anchor: 'rules-of-its-own' },
        ...counterpartsOf(`${RUST_RULES_TOOL}/${rule}`),
      ],
    }),
  );
}
