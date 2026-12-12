import type { QualityCheck } from '../checks/typed/check-types.mts';
import type { HeadPolicyFile } from '../typed/head-policy-types.mts';
import type { PackageAnalyzer } from './typed/analyzer-types.mts';
import { createQualityAreaCheckAnalyzer, SOURCE_INPUTS } from './configured-analyzers.mts';
import { sourceInputs } from '../../../../shared/input-sets/inputs.mts';
import { fieldOf, textOf, textsOf } from '../../../../shared/values/readers.mts';
import { CUSTOM_RULES_ANALYZER } from '../../../../shared/custom-rules/settings.mts';

const RULE_INPUTS = sourceInputs([...textsOf(fieldOf(SOURCE_INPUTS, 'extensions')), 'java']);

const RUNNER_FILES = [
  'languages/typescript/adapters/quality-areas/runners/custom-rules/custom-rules.mjs',
  'languages/typescript/adapters/quality-areas/runners/custom-rules/engine-passes.mjs',
  'languages/typescript/adapters/quality-areas/runners/custom-rules/rule-list.mjs',
  'shared/custom-rules/findings.mjs',
  'languages/typescript/adapters/typed-engine/compiler-binary.mjs',
  'languages/typescript/adapters/typecheck/removed-options/typescript7-config.mjs',
  'shared/custom-rules/rule-files.mjs',
  'shared/custom-rules/rule-headers.mjs',
  'shared/engine/engine-binary.mjs',
  'shared/head-policy.mjs',
];

const CUSTOM_RULES_CHECK: QualityCheck = {
  name: CUSTOM_RULES_ANALYZER,
  kind: CUSTOM_RULES_ANALYZER,
  version: '2',
  exclusions: [],
  shardWeight: 2,
  configurationFiles: RUNNER_FILES,
};

/** Adds the analyzer that runs the project's rule files when the head policy found any. */
export function applyCustomRules(
  analyzers: readonly PackageAnalyzer[],
  headPolicy: HeadPolicyFile | undefined,
): readonly PackageAnalyzer[] {
  const customRules = fieldOf(headPolicy, 'customRules');
  const sources = textsOf(fieldOf(customRules, 'sources'));
  if (sources.length === 0 || analyzers.some(({ name }) => name === CUSTOM_RULES_ANALYZER)) {
    return analyzers;
  }
  const digest = textOf(fieldOf(customRules, 'digest'));
  const analyzer: PackageAnalyzer = {
    ...createQualityAreaCheckAnalyzer(CUSTOM_RULES_CHECK, ['--rules-digest', digest]),
    requiresDependencies: false,
    inputs: RULE_INPUTS,
    resolveVersion: () => CUSTOM_RULES_CHECK.version,
  };
  return [...analyzers, analyzer];
}
