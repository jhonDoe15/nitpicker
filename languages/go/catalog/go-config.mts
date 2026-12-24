import { FORMATTERS } from './go-formatter-names.mts';
import { configError, TYPESCRIPT_ONLY_KEYS, validateStringArray } from '../../../shared/config.mts';
import { canonicalRule } from '../../../shared/exceptions/rule-names.mts';
import { rulesReportedBy } from '../../../shared/exceptions/presets/preset-rules.mts';
import { COMMON_EXCEPTION_RULES, RULE_IDS } from '../../../shared/policy.mts';
import { PACKAGE_RULE_IDS } from '../../../shared/project-rules/hygiene-rules.mts';
import { UNUSED_API_RULE_IDS } from '../../../shared/unused-api/unused-api-policy.mts';
import { GO_SIZE_RULES } from '../../../shared/project-rules/size-rules.mts';

import { suggestionOrAllowed } from '../../../shared/messages/closest-match.mts';
import { fieldOf, isPlainObject, textOf, textsOf } from '../../../shared/values/readers.mts';
import type { NitpickerConfig } from '../../../shared/values/config-types.mts';

const GO_CATALOG_TOOLS = [
  'bodyclose',
  'rowserrcheck',
  'sqlclosecheck',
  'noctx',
  'errorlint',
  'nilerr',
  'nilnil',
  'errname',
  'contextcheck',
  'containedctx',
  'fatcontext',
  'exhaustive',
  'recvcheck',
  'durationcheck',
  'makezero',
  'reassign',
  'unconvert',
  'wastedassign',
  'thelper',
  'tparallel',
  'testifylint',
  'usetesting',
  'asciicheck',
  'bidichk',
  'gocheckcompilerdirectives',
  'canonicalheader',
  'musttag',
  'perfsprint',
  'usestdlibvars',
  'sloglint',
  'spancheck',
  'gocritic',
];
export const GO_LINTER_TOOLS = [
  'vet',
  'staticcheck',
  'errcheck',
  'modernize',
  'gosec',
  'revive',
  ...GO_CATALOG_TOOLS,
  'go-rules',
];
export const GO_LINT_TOOLS = [...GO_LINTER_TOOLS, 'deadcode'];
export const GO_EXCEPTION_RULES = [
  ...rulesReportedBy('go', COMMON_EXCEPTION_RULES),
  ...GO_SIZE_RULES,
  RULE_IDS.duplicateClone,
  RULE_IDS.stabilityDirection,
  RULE_IDS.testOnlyExport,
  RULE_IDS.noProductionRuntime,
  UNUSED_API_RULE_IDS.unusedOption,
  RULE_IDS.sharedUsedByOneFeature,
  RULE_IDS.featureInternalImport,
  RULE_IDS.sharedImportsFeature,
  RULE_IDS.featureCycle,
  RULE_IDS.domainImportsAdapter,
  RULE_IDS.domainImportsIo,
  RULE_IDS.domainImportsClient,
  RULE_IDS.domainImportsLogger,
  RULE_IDS.domainImportsRandom,
  PACKAGE_RULE_IDS.unusedDependency,
  PACKAGE_RULE_IDS.unlistedDependency,
];
export const GO_ANALYZER_COMMAND = 'go-analyzer';
export const GO_SETTING_KEYS = ['formatters', 'buildTags'];
export const BUILD_TAG = /^!?[\w.]+$/u;
const TYPESCRIPT_REASON =
  'it describes the TypeScript source layout and React rules, which the Go preset does not have';
const UNSUPPORTED_KEYS = new Map<string, string>(
  TYPESCRIPT_ONLY_KEYS.filter((key) => !['exceptions', 'tools'].includes(key)).map(
    (key): [string, string] => [key, TYPESCRIPT_REASON],
  ),
);

function validateUnsupported(config: NitpickerConfig) {
  const unsupported = [...UNSUPPORTED_KEYS].find(([key]) => Object.hasOwn(config, key));
  if (unsupported !== undefined) {
    const [name, reason] = unsupported;
    throw configError(
      `"${name}" is not supported with "preset": "go": ${reason}. Not supported with go: ${[...UNSUPPORTED_KEYS.keys()].join(', ')}. Shared by all presets: thresholds, exclude, exceptions, legacyInventory`,
    );
  }
  if (config.thresholds?.['inheritanceDepth'] !== undefined) {
    throw configError(
      '"thresholds.inheritanceDepth" is not supported with "preset": "go": Go has no inheritance (embedding is composition)',
    );
  }
}

function validateFormatters(setting: unknown) {
  validateStringArray(setting, 'go.formatters');
  const formatters = textsOf(setting);
  const unknown = formatters.find((name) => !FORMATTERS.includes(name));
  if (formatters.length === 0 || unknown !== undefined) {
    throw configError(`"go.formatters" must list one or more of: ${FORMATTERS.join(', ')}`);
  }
  if (new Set(formatters).size !== formatters.length) {
    throw configError('"go.formatters" must not contain duplicates');
  }
}

function validateBuildTags(setting: unknown) {
  validateStringArray(setting, 'go.buildTags');
  const invalid = textsOf(setting).find((tag) => !BUILD_TAG.test(tag));
  if (invalid !== undefined) {
    throw configError(
      `"go.buildTags" entries must be build tag names, such as "integration": ${invalid}`,
    );
  }
}

function validateSettings(settings: unknown) {
  if (!isPlainObject(settings)) {
    throw configError('"go" must be an object');
  }
  const unknown = Object.keys(settings).find((key) => !GO_SETTING_KEYS.includes(key));
  if (unknown !== undefined) {
    throw configError(
      `unknown key "${unknown}" in "go"${suggestionOrAllowed(unknown, GO_SETTING_KEYS)}`,
    );
  }
  if (settings['formatters'] !== undefined) {
    validateFormatters(settings['formatters']);
  }
  if (settings['buildTags'] !== undefined) {
    validateBuildTags(settings['buildTags']);
  }
}

function isGoFindingRule(rule: string) {
  const [tool = ''] = rule.split('/');
  return GO_LINT_TOOLS.includes(tool) && rule.length > tool.length + 1;
}

function validateExceptionRules(exceptions: readonly unknown[]) {
  for (const [index, entry] of exceptions.entries()) {
    const rule = fieldOf(entry, 'rule');
    if (
      typeof rule !== 'string' ||
      rule === '' ||
      GO_EXCEPTION_RULES.includes(textOf(canonicalRule(rule)))
    ) {
      continue;
    }
    if (!isGoFindingRule(rule)) {
      throw configError(
        `"exceptions[${String(index)}].rule" must name a finding as it is printed, "<tool>/<rule>" (for example "vet/printf"), or one of ${GO_EXCEPTION_RULES.join(', ')}. Tools: ${GO_LINT_TOOLS.join(', ')}`,
      );
    }
  }
}

export function validateGoConfig(config: NitpickerConfig): void {
  if (config.preset !== 'go') {
    if (config.go !== undefined) {
      throw configError('"go" is only supported with "preset": "go"');
    }
    return;
  }
  validateUnsupported(config);
  if (config.go !== undefined) {
    validateSettings(config.go);
  }
  if (Array.isArray(config.exceptions)) {
    validateExceptionRules(config.exceptions);
  }
}
