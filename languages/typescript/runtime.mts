export {
  DEPENDENCY_MANIFESTS,
  detectPackageManager,
} from './adapters/dependency-graph/dependency-install/detect.mts';
export { withSharedUnusedDirectives } from './adapters/eslint/merge/unused-directives.mts';
export { testCallsOf } from './adapters/slow-tests/test-calls.mts';
export {
  prepareSnapshotDependencies,
  removeSnapshotDependencies,
} from './adapters/static-checks/dependencies.mts';
export type { Layout } from './adapters/typed/head-policy.mts';
export { copyProject } from './fix/dead-code/project-copy.mts';
export { withBaseTestRunner } from './preset/diff/base-runner.mts';
export { applyCompilerVersion } from './preset/diff/compiler/compiler-version.mts';
export {
  applyLayout,
  applyLegacyInventory,
  applyTestRunner,
  applyThresholds,
  needsProjectTypeScript,
  runsProjectTests,
} from './preset/diff/configured-analyzers.mts';
export { applyCustomRules } from './preset/diff/custom-rules.mts';
export { hasScopePackage, readManifest } from './preset/eslint-config/scope-support.mts';
export {
  resolveHeadPolicy,
  withHeadCheckoutFacts,
  withHeadPolicyFileAsync,
} from './preset/head-policy.mts';
export {
  builtInExcludedGlobs,
  defaultResolvedLayout,
  prettierPatterns,
  resolveLayout,
  resolveLayoutFor,
  sourceRoots,
  testRoots,
} from './preset/layout.mts';
export { expandBraces, PROJECT_ROOT } from './preset/layout/source-root/root-paths.mts';
export { parsedTsconfig } from './preset/modules/tsconfig-files.mts';
export {
  type CodeFolders,
  codeFolders,
  EMPTY_SOURCES_TOOL,
  emptySourcesErrors,
  emptySourcesMessage,
  sourcesElsewhere,
} from './preset/notices/empty-sources.mts';
export { isTypescriptStrictRule, mustMeetOnEditedLines } from './preset/strict-rules.mts';
export { detectTestRunner, testRunnerFor } from './preset/test-runner/detect-runner.mts';
export { withProjectTestFiles } from './preset/test-runner/test-files/project-test-files.mts';
export { startTestFileFacts } from './preset/test-runner/test-files/runner-test-files.mts';
export type { HeadPolicyFile } from './preset/typed/head-policy-types.mts';
export { startSourceWords } from './preset/typed/source-words.mts';
export {
  MINIMUM_NODE,
  OLDEST_DRIVEN_TYPESCRIPT,
  supportsRedirect,
} from './typescript-api/api-redirect.mts';
export { redirectToBundledTypeScriptApi } from './typescript-api/api-selection.mts';
