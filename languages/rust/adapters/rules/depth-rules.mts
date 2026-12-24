import { repeatFindings } from '../../../../shared/engine-checks/stated-values/stated-values.mts';
import { sharedFactFindings as untypedSharedFactFindings } from '../../../../shared/rules/facts/evaluate.mts';
import { DESIGN_RULE_IDS } from '../../../../shared/project-rules/design/design-rules.mts';
import { fieldOf, listOf } from '../../../../shared/values/readers.mts';
import type { FindingRow, RustPolicy, RustSource } from '../rust-types.mts';

const STRUCTURE_TOOL = 'structure';
const LANGUAGE = 'rust';

const sharedFactFindings: (
  facts: unknown,
  options: Readonly<Record<string, unknown>>,
) => FindingRow[] = untypedSharedFactFindings;

function designFindings(
  report: unknown,
  checked: readonly RustSource[],
  policy: RustPolicy,
): FindingRow[] {
  const depth = listOf(fieldOf(report, 'depth'));
  const design = fieldOf(report, 'design');
  const types = listOf(fieldOf(design, 'types'));
  const callables = listOf(fieldOf(design, 'callables'));
  if (depth.length === 0 && callables.length === 0) {
    return [];
  }
  const modules = checked.map((source) => ({ file: source.path, role: 'production' }));
  return sharedFactFindings(
    { modules, types, callables, depth },
    {
      language: LANGUAGE,
      analyzerName: STRUCTURE_TOOL,
      rules: [
        DESIGN_RULE_IDS.shallowModule,
        DESIGN_RULE_IDS.repeatedPolicyDecision,
        DESIGN_RULE_IDS.callerProtocol,
      ],
      policy: { exceptions: policy.exceptions ?? [] },
    },
  );
}

export function rustDepthFindings(
  report: unknown,
  checked: readonly RustSource[],
  policy: RustPolicy,
): FindingRow[] {
  const request = { analyzerName: STRUCTURE_TOOL, exceptions: policy.exceptions };
  return [
    ...designFindings(report, checked, policy),
    ...repeatFindings(request, listOf(fieldOf(report, 'repeats'))),
  ];
}
