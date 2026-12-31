import { structureFindings } from '../../../../../shared/function-reports/structure-report.mts';
import { sharedFactFindings } from '../../../../../shared/rules/facts/evaluate.mts';
import {
  hasGeneratorHeader,
  hasGeneratorMarker,
} from '../../../../../shared/conventions/generated/generator-marker.mts';
import { RULE_IDS } from '../../../../../shared/policy.mts';
import type { FactUnit } from '../../../../../shared/rules/facts/typed/fact-types.mts';
import type { FindingRow, RustContext, RustPolicy, RustSource } from '../../rust-types.mts';
import type { EngineAnswer } from '../../../../../shared/engine/model/engine-facts.mts';
import { withFreshReads } from './fresh-reads.mts';
import { functionsAsked, type RustFunction, unitsAsked } from './engine-facts.mts';
import {
  engineAnswers,
  type EngineQuestion,
} from '../../../../../shared/engine/model/engine-answers.mts';
import type { Asked } from '../../../../../shared/engine/model/listed-question/listed-question.mts';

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
): FindingRow[] {
  return functions === undefined
    ? []
    : structureFindings(
        functions.filter(({ test }) => !test),
        context.projectRoot,
        { hints: STRUCTURE_HINTS },
      );
}

function isGenerated({ text }: RustSource): boolean {
  return hasGeneratorMarker(text) || hasGeneratorHeader(text);
}

function unitsToJoin(units: readonly FactUnit[], sources: readonly RustSource[]): FactUnit[] {
  const generated = new Set(sources.filter(isGenerated).map((source) => source.path));
  return units.filter(({ file }) => !(STANDALONE_SOURCE.test(file) || generated.has(file)));
}

function alone<Result>(context: RustContext, asked: Asked<Result>): Result | undefined {
  return asked.result(engineAnswers(asked.questions, context.environment));
}

/** The functions of the production sources, from a run of the engine of its own. */
export function engineFunctions(
  context: RustContext,
  sources: readonly RustSource[],
): RustFunction[] | undefined {
  return alone(context, functionsAsked(context, sources));
}

function unitFindings(
  units: readonly FactUnit[],
  sources: readonly RustSource[],
  policy: RustPolicy,
) {
  if (units.length === 0) {
    return [];
  }
  const options = {
    language: LANGUAGE,
    analyzerName: STRUCTURE_TOOL,
    policy: { exceptions: policy.exceptions ?? [] },
  };
  return [
    ...sharedFactFindings(
      { nearDuplicateUnits: unitsToJoin(units, sources) },
      { ...options, rules: [RULE_IDS.nearDuplicate], exactCopies: 'reported' },
    ),
    ...sharedFactFindings(
      { nearDuplicateUnits: units.map(withFreshReads) },
      { ...options, rules: CONDITION_RULES },
    ),
  ];
}

/**
 * `near-duplicate`, `decided-condition` and `shorter-condition` for the Rust
 * production sources, from the engine's `rust-reuse` command and the shared proofs.
 */
export function rustUnitFindings(
  context: RustContext,
  sources: readonly RustSource[],
  { policy, functions }: { policy: RustPolicy; functions: readonly RustFunction[] },
): FindingRow[] {
  const units = alone(context, unitsAsked(context, sources));
  return units === undefined ? [] : unitFindings(units(functions), sources, policy);
}

/** The function limits and the near-duplicate rules, from the answers of a run of several. */
export function rustFactCheck(
  context: RustContext,
  sources: readonly RustSource[],
  policy: RustPolicy,
): {
  readonly questions: readonly EngineQuestion[];
  readonly findings: (answers: readonly EngineAnswer[]) => FindingRow[];
} {
  const functions = functionsAsked(context, sources);
  const units = unitsAsked(context, sources);
  return {
    questions: [...functions.questions, ...units.questions],
    findings: (answers) => {
      const found = functions.result(answers.slice(0, functions.questions.length));
      const lines = units.result(answers.slice(functions.questions.length));
      return [
        ...rustFunctionFindings(context, found),
        ...(found === undefined || lines === undefined
          ? []
          : unitFindings(lines(found), sources, policy)),
      ];
    },
  };
}
