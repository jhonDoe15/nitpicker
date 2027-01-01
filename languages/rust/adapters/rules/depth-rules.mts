import { repeatFindings } from '../../../../shared/engine-checks/stated-values/stated-values.mts';
import { sharedFactFindings } from '../../../../shared/rules/facts/evaluate.mts';
import { DESIGN_RULE_IDS } from '../../../../shared/project-rules/design/design-rules.mts';
import { fieldOf, listOf, textOf } from '../../../../shared/values/readers.mts';
import { generatedRustPaths } from '../structure/rust-sources.mts';
import type { FindingRow, RustPolicy, RustSource } from '../rust-types.mts';

const STRUCTURE_TOOL = 'structure';
const LANGUAGE = 'rust';

function writtenEntries(entries: readonly unknown[], generated: ReadonlySet<string>): unknown[] {
  return entries.filter((entry) => !generated.has(textOf(fieldOf(entry, 'file'))));
}

type Measured = {
  readonly report: unknown;
  readonly checked: readonly RustSource[];
  readonly generated: ReadonlySet<string>;
};

function designFindings(
  { report, checked, generated }: Measured,
  policy: RustPolicy,
): FindingRow[] {
  const depth = writtenEntries(listOf(fieldOf(report, 'depth')), generated);
  const design = fieldOf(report, 'design');
  const types = writtenEntries(listOf(fieldOf(design, 'types')), generated);
  const callables = writtenEntries(listOf(fieldOf(design, 'callables')), generated);
  if (depth.length === 0 && callables.length === 0) {
    return [];
  }
  const modules = checked
    .filter((source) => !generated.has(source.path))
    .map((source) => ({ file: source.path, role: 'production' }));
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
  const generated = generatedRustPaths(checked);
  const request = { analyzerName: STRUCTURE_TOOL, exceptions: policy.exceptions };
  return [
    ...designFindings({ report, checked, generated }, policy),
    ...repeatFindings(request, writtenEntries(listOf(fieldOf(report, 'repeats')), generated)),
  ];
}
