import { structureFindings } from '../../../../../shared/function-reports/structure-report.mts';
import { sharedFactFindings } from '../../../../../shared/rules/facts/evaluate.mts';
import { RULE_IDS } from '../../../../../shared/policy.mts';
import type { FactUnit } from '../../../../../shared/rules/facts/typed/fact-types.mts';
import { generatedRustPaths } from '../rust-sources.mts';
import type { FindingRow, RustContext, RustPolicy, RustSource } from '../../rust-types.mts';
import { withFreshReads } from './fresh-reads.mts';
import { engineFunctions, engineUnits, type RustFunction } from './engine-facts.mts';

const STRUCTURE_TOOL = 'structure';
const LANGUAGE = 'rust';
const CONDITION_RULES = [RULE_IDS.decidedCondition, RULE_IDS.shorterCondition];
const STANDALONE_SOURCE =
  /^(?!(?:.*\/)?src\/.*(?:examples\/|build\.rs$))(?:.*\/)?(?:examples\/|build\.rs$)/u;
const STRUCTURE_HINTS = {
  maxControlNesting:
    'An `else if` chain counts as one level; return early, use `?` or `let ... else`, or move what nests inside a branch into a helper function.',
  parameters:
    'Group related parameters into a struct, or pass an options struct; `self` does not count.',
};

/**
 * The function limits of the Rust production sources (`function-lines-limit`,
 * `function-statements-limit`, `function-control-nesting-limit`, `function-parameters-limit`,
 * `function-complexity-limit`), from the engine's `rust-structure` command.
 */
export function rustFunctionFindings(
  context: RustContext,
  functions: readonly RustFunction[] | undefined,
  sources: readonly RustSource[] = [],
): FindingRow[] {
  const generated = generatedRustPaths(sources);
  return functions === undefined
    ? []
    : structureFindings(
        functions.filter(({ test, file }) => !(test || generated.has(file))),
        context.projectRoot,
        { hints: STRUCTURE_HINTS },
      );
}

function writtenUnits(units: readonly FactUnit[], sources: readonly RustSource[]): FactUnit[] {
  const generated = generatedRustPaths(sources);
  return units.filter(({ file }) => !generated.has(file));
}

export { engineFunctions };

/**
 * `near-duplicate`, `decided-condition` and `shorter-condition` for the Rust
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
  const written = writtenUnits(units, sources);
  const options = {
    language: LANGUAGE,
    analyzerName: STRUCTURE_TOOL,
    policy: { exceptions: policy.exceptions ?? [] },
  };
  return [
    ...sharedFactFindings(
      { nearDuplicateUnits: written.filter(({ file }) => !STANDALONE_SOURCE.test(file)) },
      { ...options, rules: [RULE_IDS.nearDuplicate], exactCopies: 'reported' },
    ),
    ...sharedFactFindings(
      { nearDuplicateUnits: written.map(withFreshReads) },
      { ...options, rules: CONDITION_RULES },
    ),
  ];
}
