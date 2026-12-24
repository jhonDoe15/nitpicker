import { sharedFactFindings as untypedSharedFactFindings } from '../../../../shared/rules/facts/evaluate.mts';
import { PUBLIC_FACES } from '../../../../shared/rules/features/feature-roles.mts';
import { FEATURE_RULE_IDS } from '../../../../shared/project-rules/fact-rules.mts';
import { fieldOf, listOf } from '../../../../shared/values/readers.mts';
import type { FindingRow, RustPolicy, RustSource } from '../rust-types.mts';

const COUPLING_TOOL = 'coupling';
const LANGUAGE = 'rust';

const sharedFactFindings: (
  facts: unknown,
  options: Readonly<Record<string, unknown>>,
) => FindingRow[] = untypedSharedFactFindings;

export function rustBoundaryFindings(
  report: unknown,
  checked: readonly RustSource[],
  policy: RustPolicy,
): FindingRow[] {
  const imports = listOf(fieldOf(report, 'imports'));
  if (imports.length === 0) {
    return [];
  }
  const modules = checked.map((source) => ({ file: source.path, role: 'production' }));
  return sharedFactFindings(
    { modules, imports },
    {
      language: LANGUAGE,
      analyzerName: COUPLING_TOOL,
      publicFace: PUBLIC_FACES.rust,
      rules: [
        FEATURE_RULE_IDS.featureInternalImport,
        FEATURE_RULE_IDS.sharedImportsFeature,
        FEATURE_RULE_IDS.featureCycle,
      ],
      policy: { layout: policy['layout'] ?? {}, exceptions: policy.exceptions ?? [] },
    },
  );
}
