import { ARCHITECTURE_CONFIG, POLICY_TYPESCRIPT_CONFIG } from '../dependency-graph/cruise.mts';
import { RULE_AREAS } from '../eslint-plugin/rule-data/rule-areas.mts';
import { PROJECT_TOOL_FILES } from '../project-tools/project-config-files.mts';

export const JAVASCRIPT_PRESET_FILE = 'languages/javascript/preset/javascript-preset.mjs';

const PLUGIN = 'languages/typescript/preset/eslint-plugin';

/** What our own ESLint rules load: a stored result is dropped when one of these changes. */
export const PLUGIN_FILES = [
  `${PLUGIN}/index.mjs`,
  ...RULE_AREAS.map((area) => `${PLUGIN}/rule-data/${area}.json`),
];

export const POLICY_FILES = [
  ...PLUGIN_FILES,
  'shared/test-timeouts/resolve.mjs',
  'shared/paths/glob.mjs',
  'shared/head-policy.mjs',
  'shared/policy.mjs',
  'shared/traversal.mjs',
  'shared/hygiene/migrations/migration-files.mjs',
  'shared/joins/crossed-collections.mjs',
  'languages/typescript/preset/layout.mjs',
  'languages/typescript/preset/head-policy.mjs',
  JAVASCRIPT_PRESET_FILE,
  'languages/javascript/preset/eslint-dialect.mjs',
  'languages/typescript/preset/eslint-config/concurrency/atomic-updates.mjs',
  'languages/typescript/preset/eslint-config/exceptions.mjs',
  'languages/typescript/preset/eslint-config/policies/error-wrapping-policy.mjs',
  'languages/typescript/preset/eslint-config/strict.mjs',
  'languages/typescript/preset/eslint-config/strict/strict-control-flow.mjs',
  'languages/typescript/preset/eslint-config/truthiness/truthiness-rules.mjs',
  'languages/typescript/preset/eslint-config/logic/logic-rules.mjs',
  'languages/typescript/preset/eslint-config/policy/naming/naming-convention.mjs',
  'languages/typescript/preset/eslint-config/policy/production-policy.mjs',
  'languages/typescript/preset/eslint-config/policy/security-facts.mjs',
  'languages/typescript/preset/eslint-config/policy/learned-options.mjs',
  'languages/typescript/preset/structure/reuse/reuse-paths.mjs',
  'languages/typescript/preset/eslint-config/strict-adapters.mjs',
  'languages/typescript/preset/eslint-config/strict/strict-declarations.mjs',
  'languages/typescript/preset/eslint-config/strict/strict-domain.mjs',
  'languages/typescript/preset/eslint-config/strict/strict-escape-hatches.mjs',
  'languages/typescript/preset/eslint-config/strict-tests.mjs',
  'languages/typescript/preset/eslint-config/registry/policy-namespaces.mjs',
  'languages/typescript/preset/eslint-config/scope-support.mjs',
  'languages/typescript/preset/eslint-config/shipped/engine-question.mjs',
  'languages/typescript/preset/eslint-config/shipped/policy-entries.mjs',
  'languages/typescript/preset/eslint-config/shipped/policy-request.mjs',
  'languages/typescript/preset/eslint-config/shipped/policy-values.mjs',
  'languages/typescript/preset/eslint-config/shipped/runner-values.mjs',
  'languages/typescript/preset/eslint-config/server/server-rules.mjs',
  'languages/typescript/preset/eslint-config/server/server-scope.mjs',
  'languages/typescript/preset/libraries/file-libraries.mjs',
  'languages/typescript/preset/libraries/logger-libraries.mjs',
  'languages/typescript/preset/libraries/project-libraries.mjs',
  'languages/typescript/preset/libraries/validation-libraries.mjs',
  'languages/typescript/preset/eslint-config/i18n/i18n-engine.mjs',
  'languages/typescript/preset/eslint-config/i18n/i18n-filters.mjs',
  'languages/typescript/preset/eslint-config/i18n/i18n-plugin.mjs',
  'languages/typescript/preset/eslint-config/i18n/i18n-rules.mjs',
  'languages/typescript/preset/eslint-config/react/react-plugins.mjs',
  'languages/typescript/preset/eslint-config/react/react-rules.mjs',
  'languages/typescript/preset/eslint-config/react/react-scope.mjs',
  'languages/typescript/preset/eslint-config/rule-hints.mjs',
];

export const DEPENDENCY_GRAPH_FILES = [
  ARCHITECTURE_CONFIG,
  'languages/typescript/preset/dependency-graph/cruise.mjs',
  POLICY_TYPESCRIPT_CONFIG,
  'languages/typescript/adapters/dependency-graph/project-config/dependency-cruiser-layers.mjs',
  'languages/typescript/adapters/dependency-graph/project-dependency-graph.mjs',
  'languages/typescript/adapters/dependency-graph/cruiser/compact-graph.mjs',
  'languages/typescript/adapters/dependency-graph/shared-graph/project-modules.mjs',
  ...PROJECT_TOOL_FILES,
];

export const TEST_RUNNER_CONFIGURATION_FILES = [
  'core/tooling/host-environment.mjs',
  'shared/conventions/read-inside.mjs',
  'shared/conventions/tool-precedence.mjs',
  'languages/typescript/preset/project-configs/config-module.mjs',
  'languages/typescript/preset/project-configs/test-runner/mocha-config.mjs',
  'languages/typescript/preset/project-configs/test-runner/test-retry.mjs',
  'languages/typescript/preset/project-configs/test-runner/test-runner-config.mjs',
  'languages/typescript/preset/test-environment/files/config-files.mjs',
  'languages/typescript/preset/test-environment/read-environment.mjs',
  'languages/typescript/preset/test-runner/detect-runner.mjs',
  'languages/typescript/preset/test-runner/mocha-config-files.mjs',
  'languages/typescript/preset/test-runner/test-files/mocha-options.mjs',
  'languages/typescript/preset/test-runner/runners.mjs',
  'languages/typescript/preset/test-runner/script-command.mjs',
];
