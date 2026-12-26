import { configError, TYPESCRIPT_ONLY_KEYS } from '../../../shared/config.mts';
import { canonicalRule } from '../../../shared/exceptions/rule-names.mts';
import { rulesReportedBy } from '../../../shared/exceptions/presets/preset-rules.mts';
import { COMMON_EXCEPTION_RULES, RULE_IDS } from '../../../shared/policy.mts';
import { PACKAGE_RULE_IDS } from '../../../shared/project-rules/hygiene-rules.mts';
import { fieldOf, textOf } from '../../../shared/values/readers.mts';
import type { NitpickerConfig } from '../../../shared/values/config-types.mts';

export const RUST_PRESET = 'rust';
export const RUST_ANALYZER_NAME = 'rust';
export const RUST_ANALYZER_COMMAND = 'rust-analysis';
export const RUST_TESTS_ANALYZER_NAME = 'rust-tests';
export const RUST_MUTATION_ANALYZER_NAME = 'mutation';
export const RUST_DEPENDENCIES_ANALYZER_NAME = 'rust-dependencies';
export const NESTED_PROJECTS_OPTION = '--nested-projects';
export const LIVE_ROOT_OPTION = '--live-root';
export const RUST_BUILD_PART = 'build';
export const RUST_LINT_TOOLS: readonly string[] = ['clippy', 'rustc'];
export const CARGO_DENY_TOOL = 'cargo-deny';
export const RUST_RULES_TOOL = 'rust-rules';
export const RUST_TEST_TOOLS: readonly string[] = ['tests', 'test-runtime', 'coverage', 'crap'];
export const RUST_DEPENDENCY_TOOLS: readonly string[] = [CARGO_DENY_TOOL, 'dependencies'];
export const RUST_PART_NAMES: readonly string[] = [
  RUST_ANALYZER_NAME,
  RUST_TESTS_ANALYZER_NAME,
  RUST_MUTATION_ANALYZER_NAME,
  RUST_DEPENDENCIES_ANALYZER_NAME,
];
export const RUST_FORMAT_TOOL = 'rustfmt';
export const RUST_REPORTED_TOOLS: readonly string[] = [
  RUST_FORMAT_TOOL,
  ...RUST_LINT_TOOLS,
  'build',
  'structure',
  'coupling',
  RUST_RULES_TOOL,
];
export const RUST_EXCEPTION_RULES: readonly string[] = [
  ...rulesReportedBy(RUST_PRESET, COMMON_EXCEPTION_RULES),
  PACKAGE_RULE_IDS.unusedDependency,
  RULE_IDS.packageCycle,
];
const OWN_RULE_TOOLS: readonly string[] = [...RUST_LINT_TOOLS, CARGO_DENY_TOOL, RUST_RULES_TOOL];

const TYPESCRIPT_REASON =
  'it describes the TypeScript source layout and React rules, which the Rust preset does not have';
const UNSUPPORTED_KEYS = TYPESCRIPT_ONLY_KEYS.filter(
  (key) => !['exceptions', 'tools'].includes(key),
);

function validateUnsupported(config: NitpickerConfig): void {
  const unsupported = UNSUPPORTED_KEYS.find((key) => Object.hasOwn(config, key));
  if (unsupported !== undefined) {
    throw configError(
      [
        `"${unsupported}" is not supported with "preset": "rust": ${TYPESCRIPT_REASON}.`,
        `Not supported with rust: ${UNSUPPORTED_KEYS.join(', ')}.`,
        'Shared by all presets: thresholds, exclude, exceptions, legacyInventory',
      ].join(' '),
    );
  }
}

export function isRustFindingRule(rule: string): boolean {
  const [tool = ''] = rule.split('/');
  return OWN_RULE_TOOLS.includes(tool) && rule.length > tool.length + 1;
}

function validateExceptionRules(exceptions: readonly unknown[]): void {
  for (const [index, entry] of exceptions.entries()) {
    const rule = fieldOf(entry, 'rule');
    if (
      typeof rule !== 'string' ||
      rule === '' ||
      RUST_EXCEPTION_RULES.includes(textOf(canonicalRule(rule))) ||
      isRustFindingRule(rule)
    ) {
      continue;
    }
    throw configError(
      [
        `"exceptions[${String(index)}].rule" must name a finding as it is printed,`,
        `"<tool>/<rule>" (for example "clippy/unwrap_used" or "cargo-deny/duplicate"), or one of ${RUST_EXCEPTION_RULES.join(', ')}.`,
        `Tools: ${OWN_RULE_TOOLS.join(', ')}`,
      ].join(' '),
    );
  }
}

export function validateRustConfig(config: NitpickerConfig): void {
  if (config.preset !== RUST_PRESET) {
    return;
  }
  validateUnsupported(config);
  if (Array.isArray(config.exceptions)) {
    validateExceptionRules(config.exceptions);
  }
}
