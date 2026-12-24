import { structureFindings } from '../../../../../shared/ingest/structure-report.mts';
import { sharedFactFindings as untypedSharedFactFindings } from '../../../../../shared/rules/facts/evaluate.mts';
import { RULE_IDS } from '../../../../../shared/policy.mts';
import type { FindingRow, RustContext, RustPolicy, RustSource } from '../../rust-types.mts';
import { withChangingNames } from './changing-names.mts';
import { engineFunctions, engineUnits, type RustFunction } from './engine-facts.mts';

const STRUCTURE_TOOL = 'structure';
const LANGUAGE = 'rust';
const CONDITION_RULES = [
  RULE_IDS.decidedCondition,
  RULE_IDS.duplicateBranch,
  RULE_IDS.shorterCondition,
];
const STRUCTURE_HINTS = {
  maxControlNesting:
    'An `else if` chain counts as one level; return early, use `?` or `let ... else`, or move what nests inside a branch into a helper function.',
  parameters:
    'Group related parameters into a struct, or pass an options struct; `self` counts as a parameter.',
};

const sharedFactFindings: (
  facts: unknown,
  options: Readonly<Record<string, unknown>>,
) => FindingRow[] = untypedSharedFactFindings;

/**
 * The function limits of the Rust production sources (`function-lines-limit`,
 * `function-statements-limit`, `function-control-nesting-limit`, `function-parameters-limit`,
 * `function-complexity-limit`), from the engine's `rust-structure` command.
 */
export function rustFunctionFindings(
  context: RustContext,
  functions: readonly RustFunction[] | undefined,
): FindingRow[] {
  return functions === undefined
    ? []
    : structureFindings(
        functions.filter(({ test }) => !test),
        context.projectRoot,
        { hints: STRUCTURE_HINTS },
      );
}

export { engineFunctions };

/**
 * `near-duplicate`, `decided-condition`, `duplicate-branch` and `shorter-condition` for the Rust
 * production sources, from the engine's `rust-reuse` command and the shared proofs.
 */
export function rustUnitFindings(
  context: RustContext,
  sources: readonly RustSource[],
  { policy, functions }: { policy: RustPolicy; functions: readonly RustFunction[] },
): FindingRow[] {
  const units = engineUnits(context, sources, functions);
  if (units === undefined || units.length === 0) {
    return [];
  }
  const options = {
    language: LANGUAGE,
    analyzerName: STRUCTURE_TOOL,
    policy: { exceptions: policy.exceptions ?? [] },
  };
  return [
    ...sharedFactFindings(
      { nearDuplicateUnits: units },
      { ...options, rules: [RULE_IDS.nearDuplicate] },
    ),
    ...sharedFactFindings(
      { nearDuplicateUnits: units.map(withChangingNames) },
      { ...options, rules: CONDITION_RULES },
    ),
  ];
}
