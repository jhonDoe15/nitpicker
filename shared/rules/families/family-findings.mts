import { FAMILY_RULE_IDS } from '../../project-rules/families/family-rules.mts';
import { ruleFindingFactory } from '../finding-parts.mts';
import type { Finding } from '../../values/findings.mts';
import type { ReuseModule } from '../facts/typed/reuse-module-types.mts';
import type { EvaluatorInput, FactEvaluator } from '../facts/typed/evaluate-types.mts';
import type { FamilyFinding } from './typed/family-types.mts';
import { parallelModuleFindings } from './parallel/parallel-modules.mts';
import { repeatedKeyTableFindings } from './tables/repeated-key-tables.mts';

type FamilyRule = (modules: readonly ReuseModule[], finding: FamilyFinding) => Finding[];

const RULES: Readonly<Record<string, FamilyRule>> = {
  [FAMILY_RULE_IDS.parallelModules]: parallelModuleFindings,
  [FAMILY_RULE_IDS.repeatedKeyTable]: repeatedKeyTableFindings,
};

export const FAMILY_EVALUATORS: Readonly<Record<string, FactEvaluator>> = Object.fromEntries(
  Object.entries(RULES).map(([rule, findings]) => [
    rule,
    ({ modules, context }: EvaluatorInput) =>
      findings(
        modules,
        ruleFindingFactory(context, () => true),
      ),
  ]),
);
