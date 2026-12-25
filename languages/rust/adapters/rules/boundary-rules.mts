import { featureFactAnalysis as untypedFeatureFactAnalysis } from '../../../../shared/rules/facts/evaluate.mts';
import { PUBLIC_FACES } from '../../../../shared/rules/features/feature-roles.mts';
import { FEATURE_RULE_IDS } from '../../../../shared/project-rules/fact-rules.mts';
import { hasGeneratorMarker } from '../../../../shared/conventions/generated/generator-marker.mts';
import { rustCycleFindings, type FeatureView } from './cycles/module-cycles.mts';
import { fieldOf, listOf, objectOf, textsOf } from '../../../../shared/values/readers.mts';
import type { FindingRow, RustPolicy, RustSource } from '../rust-types.mts';

const COUPLING_TOOL = 'coupling';
const LANGUAGE = 'rust';

const featureFactAnalysis: (
  facts: unknown,
  options: Readonly<Record<string, unknown>>,
) => FeatureView & { readonly findings: FindingRow[] } = untypedFeatureFactAnalysis;

const MODULE_FILE = /\/(?!(?:mod|lib|main)\.rs$)([^/]+)\.rs$/u;

function singleFileModules(checked: readonly RustSource[]): string[] {
  const folders = new Set(
    checked.flatMap(({ path }) => {
      const parts = path.split('/');
      return parts.slice(1).map((_, index) => parts.slice(0, index + 1).join('/'));
    }),
  );
  return checked
    .filter(({ path }) => MODULE_FILE.test(path))
    .map(({ path }) => path.slice(0, -'.rs'.length))
    .filter((module) => !folders.has(module));
}

function rustLayout(checked: readonly RustSource[], configured: unknown): Record<string, unknown> {
  const layout: Record<string, unknown> = { ...objectOf(configured) };
  return {
    ...layout,
    notFeatures: [...textsOf(layout['notFeatures'] ?? []), 'src'],
    notFeatureFolders: [
      ...textsOf(layout['notFeatureFolders'] ?? []),
      ...singleFileModules(checked),
    ],
  };
}

export function rustBoundaryFindings(
  report: unknown,
  checked: readonly RustSource[],
  policy: RustPolicy,
): FindingRow[] {
  const imports = listOf(fieldOf(report, 'imports'));
  if (imports.length === 0) {
    return [];
  }
  const modules = checked.map((source) => ({
    file: source.path,
    role: 'production',
    generated: hasGeneratorMarker(source.text),
  }));
  const features = featureFactAnalysis(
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
      policy: {
        layout: rustLayout(checked, policy['layout']),
        exceptions: policy.exceptions ?? [],
      },
    },
  );
  const production = new Set(modules.filter(({ generated }) => !generated).map(({ file }) => file));
  return [
    ...features.findings,
    ...rustCycleFindings({ report, checked: production, features }, policy),
  ];
}
